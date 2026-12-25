using System;

namespace Jwala.Dsp;

/// <summary>
/// The FALCON head: a four-channel 100 W head based on the Diezel VH4: its controls and what its owner's manual says of each channel,
/// not its schematic. Every channel is a complete preamp with its own GAIN, VOLUME, TREBLE, MIDDLE and BASS: 1 clean, 2 crunch,
/// 3 heavy rhythm, 4 lead. A port of rust/src/dsp/amp_falcon.rs, which describes the circuit. The stages are LEAD II's circuit-level
/// triodes (HiGain.Stage); the VOLUMEs, MIX, MUTE and the power amp (Power) are in AmpEngine.
/// </summary>
public sealed class Falcon
{
    const double OutScale = 1.0 / 150.0, GainPot = 1e6, GainSeries = 220e3, StackMakeup = 3.2, BodyHz = 170;
    /// <summary>Each channel's tone stack: treble, bass, mid pots, slope, treble, bass, mid caps.</summary>
    static readonly double[][] Stack =
    {
        new[] { 250e3, 250e3, 25e3, 82e3, 250e-12, 100e-9, 47e-9 },
        new[] { 250e3, 1e6, 25e3, 33e3, 560e-12, 22e-9, 22e-9 },
        new[] { 250e3, 1e6, 25e3, 47e3, 470e-12, 22e-9, 22e-9 },
        new[] { 250e3, 1e6, 25e3, 39e3, 390e-12, 22e-9, 22e-9 },
    };
    /// <summary>GAIN's taper, the cap over its pot (on channels 1 and 2 without and with BRIGHT), and the channel's level.</summary>
    static readonly double[] Taper = { 2.0, 2.3, 2.6, 2.6 };
    static readonly double[,] BrightCap = { { 20e-12, 220e-12 }, { 80e-12, 390e-12 }, { 120e-12, 120e-12 }, { 70e-12, 70e-12 } };
    static readonly double[] Trim = { 2.1, 1.05, 1.05, 0.95 };
    /// <summary>Level out of channel 1's tone stack, into its GAIN pot.</summary>
    const double CleanDrive = 2.0;
    /// <summary>After the clipping: lows put back (dB), and a mid peak (Hz, dB).</summary>
    static readonly double[] Body = { 3, 2, 4, 3 };
    static readonly (double Hz, double Db)[] Mids = { (500, 0), (650, -1.5), (600, -2), (800, 2) };
    /// <summary>How far each tone control's active band goes either way (dB).</summary>
    const double ReachBass = 4, ReachMiddle = 4, ReachTreble = 4;

    /// <summary>Channels 3 and 4: bass cut ahead of the gain stages (Hz), level into the GAIN pot, the third stage's and the cold
    /// clipper's dividers, the low-pass after the clipper (Hz).</summary>
    readonly record struct Heavy(double Tight, double Drive, double PadS, double PadG, double ClipS, double ClipG, double Smooth);
    static readonly Heavy[] Heavies = { new(150, 1.0, 1e6, 47e3, 680e3, 220e3, 7000), new(95, 1.25, 1e6, 56e3, 680e3, 220e3, 5000) };

    /// <summary>Four EL34-family valves under more feedback than a vintage British amp's: tight, with a stiff supply and plenty of clean power.</summary>
    public static readonly Voicing Power = Voicing.EL34 with { Feedback = 0.60, ToneRange = 0.95, SpkRes = 2.0, SpkResHz = 88, SpkRise = 2.4, PresenceHz = 2400, OtHz = 14000, Sag = 0.05, Knee = 3.4, Drive = 0.58, OutTrim = 0.80 };
    /// <summary>The power amp's own fixed depth (DEEP is ahead of it), and how much louder SEND 2 is with MIX at 10 (dB).</summary>
    public const double Depth = 0.25, SendDb = 10;
    const double DeepDb = 10, DeepHz = 80;

    /// <summary>The selected channel's settings, 0..1, and DEEP. Bright is for channels 1 and 2.</summary>
    public readonly record struct Knobs(double Gain, double Treble, double Middle, double Bass, double Deep, bool Bright);

    readonly double fs;
    readonly HiGain.Stage v1, clean;
    readonly HiGain.Stage[] crunch, heavy;
    readonly ToneStack[] tone;
    Biquad bright, body, mids, wideLow, wideMid, wideHigh, deep;
    OnePole tight, smooth, dc;
    /// <summary>A channel's stages thump as they find their operating points when it is selected: its output stays shut for Settle
    /// seconds, then opens over Open, as the original's relays mute between channels. awake counts the samples since.</summary>
    const double Settle = 0.02, Open = 0.04;
    double awake;
    double gain = -1;
    int ch;
    Knobs? last;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Falcon(double fs)
    {
        this.fs = fs;
        // Vb, Rp, Rk, Ck, Ro, Cc, Rs, Rg, Rgs, Cm, PlateLp; behind a GAIN pot (Set replaces Rs and Rg)
        var pot = new HiGain.Circuit(365, 120e3, 1.8e3, 0.68e-6, 45e3, 22e-9, GainSeries, GainPot, 0, 110e-12, 0);
        v1 = new(fs, pot with { Rk = 1.5e3, Ck = 1e-6, Ro = 10e3, Cc = 0, Rs = 0, Rg = 1e6, Rgs = 33e3, Cm = 130e-12 });
        clean = new(fs, pot with { Rk = 1.5e3, Ck = 4.7e-6, Rgs = 10e3 });
        crunch = new HiGain.Stage[] { new(fs, pot with { Ck = 1e-6 }), new(fs, pot with { Rk = 2.2e3, Ck = 0.68e-6, Rs = 680e3, Rg = 82e3 }) };
        heavy = new HiGain.Stage[]
        {
            new(fs, pot),
            new(fs, pot with { Rk = 2.2e3, Ck = 0.47e-6 }),
            new(fs, pot with { Rk = 15e3, Ck = 0, Cm = 20e-12 }),
            // drives the follower, from behind a grid stopper that rounds what it is handed
            new(fs, pot with { Rp = 220e3, Ck = 1e-6, Ro = 90e3, Rs = 0, Rg = 330e3, Rgs = 150e3, Cm = 100e-12 }),
        };
        tone = Array.ConvertAll(Stack, s => new ToneStack(fs, s));
        dc.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        v1.Reset(); clean.Reset();
        foreach (var s in crunch) s.Reset();
        foreach (var s in heavy) s.Reset();
        bright.Reset(); body.Reset(); mids.Reset(); wideLow.Reset(); wideMid.Reset(); wideHigh.Reset(); deep.Reset(); tight.Reset(); smooth.Reset(); dc.Reset();
        awake = 0; gain = -1; last = null;
    }

    /// <summary>A GAIN pot's divider with a cap from its top to its wiper, normalised to 1 at DC.</summary>
    static void SetBright(ref Biquad b, double fs, double r1, double r2, double c)
    {
        double t = r1 * c, lim = (r1 + r2) / (r1 + r2 + GainSeries);
        b.Analog(fs, r1 + r2, (r1 + r2) * t, 0, r1 + r2, (r2 + (1 - lim) * r1 + 0.12 * r1) * t, 0);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples: the selected channel (0..3) and its settings.</summary>
    public void Set(int c, Knobs k, int n, double baseRate)
    {
        bool switched = c != ch || last == null;
        if (c != ch) { awake = 0; gain = -1; ch = c; }
        double prev = gain;
        gain = prev < 0 ? k.Gain : prev + (1 - Math.Exp(-n / (baseRate * 0.02))) * (k.Gain - prev);
        if (switched || last?.Bright != k.Bright || Math.Abs(gain - prev) > 1e-7)
        {
            double w = Math.Max(Math.Pow(Math.Clamp(gain, 0, 1), Taper[c]), 0.001);
            double r1 = (1 - w) * GainPot, r2 = w * GainPot;
            (c == 0 ? clean : c == 1 ? crunch[0] : heavy[0]).SetInput(GainSeries + r1, r2);
            SetBright(ref bright, fs, r1, r2, BrightCap[c, k.Bright ? 1 : 0]);
        }
        if (!switched && last == k) return;
        last = k;
        tone[c].Set(k.Treble, k.Middle, k.Bass);
        wideLow.LowShelf(fs, 130, ReachBass * (2 * k.Bass - 1));
        wideMid.Peak(fs, 700, 0.6, ReachMiddle * (2 * k.Middle - 1));
        wideHigh.HighShelf(fs, 3000, ReachTreble * (2 * k.Treble - 1));
        deep.Peak(fs, DeepHz, 0.8, DeepDb * k.Deep);
        body.LowShelf(fs, BodyHz, Body[c]);
        mids.Peak(fs, Mids[c].Hz, 0.7, Mids[c].Db);
        if (c >= 2 && switched)
        {
            var h = Heavies[c - 2];
            tight.SetLowPass(fs, h.Tight);
            smooth.SetLowPass(fs, h.Smooth);
            heavy[1].SetInput(h.PadS, h.PadG);
            heavy[2].SetInput(h.ClipS, h.ClipG);
        }
    }

    /// <summary>The cathode follower: as its grid is pushed up it loads the stage before it, which rounds the peaks on that side.</summary>
    static double Follower(double v)
    {
        const double Knee = 35, Span = 120;
        if (v <= Knee) return v;
        double d = v - Knee;
        return Knee + d / (1 + d / Span);
    }

    /// <summary>One oversampled sample, in volts at the input jack, to the level the VOLUME expects (after the tone section and DEEP).</summary>
    public double Process(double v)
    {
        v = v1.Process(v);
        if (ch == 0)
        {
            v = tone[0].Process(v) * CleanDrive;
            v = dc.HighPass(clean.Process(bright.Process(v))) * OutScale;
        }
        else
        {
            if (ch == 1) v = crunch[1].Process(crunch[0].Process(bright.Process(v)));
            else
            {
                v = heavy[0].Process(bright.Process(tight.HighPass(v) * Heavies[ch - 2].Drive));
                v = heavy[3].Process(smooth.LowPass(heavy[2].Process(heavy[1].Process(v))));
            }
            v = tone[ch].Process(dc.HighPass(Follower(v)) * OutScale) * StackMakeup;
        }
        v = wideHigh.Process(wideMid.Process(wideLow.Process(mids.Process(body.Process(v)))));
        v = deep.Process(v) * Trim[ch];
        double open = awake - Settle * fs;
        if (open >= Open * fs) return v;
        awake++;
        double f = Math.Max(open / (Open * fs), 0);
        return v * f * f;
    }
}
