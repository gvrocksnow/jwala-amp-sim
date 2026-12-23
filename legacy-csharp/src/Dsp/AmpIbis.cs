using System;

namespace Jwala.Dsp;

/// <summary>
/// The IBIS head: a four-channel 100 W EL34 head based on the Bogner Ecstasy 104BV: its size, layout and controls, not its schematic. Channels 1 (clean)
/// and 2 (crunch) share one BASS / MIDDLE / TREBLE, channels 3 (high gain) and 4 (lead) the other, and every channel has its
/// own GAIN and VOLUME. A port of rust/src/dsp/amp_ibis.rs, which describes the circuit. The stages are LEAD II's
/// circuit-level triodes (HiGain.Stage); the VOLUMEs, the MASTER and the power amp (Power) are in AmpEngine.
/// </summary>
public sealed class Ibis
{
    const double OutScale = 1.0 / 150.0, GainPot = 1e6, GainSeries = 220e3, StackMakeup = 3.2, BodyHz = 180;
    /// <summary>Tone stacks: treble, bass, mid pots, slope, treble, bass, mid caps. Channels 1 and 2's; channels 3 and 4's; and
    /// theirs with SHIFT, which moves the mid dip down and lets more of the upper mids through.</summary>
    static readonly double[] LowStack = { 250e3, 1e6, 25e3, 56e3, 330e-12, 47e-9, 22e-9 };
    static readonly double[] HighStack = { 250e3, 1e6, 25e3, 39e3, 470e-12, 22e-9, 22e-9 };
    static readonly double[] ShiftStack = { 250e3, 1e6, 25e3, 47e3, 1000e-12, 22e-9, 47e-9 };

    /// <summary>Channel 3 or 4 without and with MODERN: bass cut ahead of the clipping (Hz), the cold clipper's divider, the
    /// low-pass after it (Hz), level, the lows put back after the clipping and the lower mids taken out there (dB).</summary>
    readonly record struct Lead(double Tight, double PadS, double PadG, double Smooth, double Trim, double Body, double Mids);
    static readonly Lead[,] Leads =
    {
        { new(60, 1e6, 200e3, 3600, 1.0, 2.5, 0), new(130, 680e3, 330e3, 9000, 1.15, 7, -6) },
        { new(75, 820e3, 220e3, 2800, 0.95, 2.5, 0), new(140, 680e3, 330e3, 8000, 1.1, 7, -5) },
    };
    /// <summary>A gain mode's changes to channel 3 or 4: drive into its GAIN pot and into the cold clipper, bass cut, low-pass,
    /// level, mids (dB). Each channel's HOT, middle and PLEXI / 80S.</summary>
    readonly record struct Mode(double Drive, double Pad, double Tight, double Smooth, double Trim, double Mids);
    static readonly Mode[,] Modes =
    {
        { new(1.5, 1.5, 1.35, 0.95, 0.93, 1.5), new(1, 1, 1, 1, 1, 0), new(0.16, 0.4, 0.6, 2.4, 1.6, 1.0) },
        { new(1.5, 1.5, 1.25, 0.95, 0.97, 1.5), new(1, 1, 1, 1, 1, 0), new(0.1, 0.45, 1.5, 2.8, 1.2, -2.0) },
    };
    /// <summary>BOOST's extra drive into channels 3 and 4.</summary>
    const double BoostGain = 2;
    /// <summary>PRE EQ's low shelf and upper-mid peak (dB).</summary>
    static readonly double[,] PreEqs = { { 0, 0 }, { -4, 2.5 }, { -7, 5 } };
    /// <summary>Each channel's GAIN taper, bright cap in BRIGHT's three positions (channel 1 has no BRIGHT); channel 1's and 2's level and body shelf (dB).</summary>
    static readonly double[] Taper = { 2.0, 2.4, 2.6, 2.6 };
    static readonly double[,] BrightCap = { { 80e-12, 80e-12, 80e-12 }, { 20e-12, 75e-12, 150e-12 }, { 30e-12, 100e-12, 220e-12 }, { 30e-12, 85e-12, 180e-12 } };
    static readonly double[] LowTrim = { 1.3, 1.25 }, LowBody = { 3, 2.5 };

    /// <summary>The selected channel's settings: knobs 0..1 and its switches (SCOOP and PRE EQ on channel 1; BRIGHT on 2, 3 and 4;
    /// MODERN, SHIFT, the gain mode and BOOST on 3 and 4). Bright and PreEq go 0..2 up, Mode 0..2 from HOT down.</summary>
    public readonly record struct Knobs(double Gain, double Bass, double Middle, double Treble, int Bright, bool Scoop, int PreEq, bool Modern, bool Shift, int Mode, bool Boost);

    /// <summary>Four EL34s with more feedback round them than the K-800's, so PRESENCE and DEPTH have something to work on.</summary>
    public static readonly Voicing Power = Voicing.EL34 with { Feedback = 0.32, SpkRes = 1.7, SpkResHz = 95, SpkRise = 2.1, OtHz = 12000, Sag = 0.07, Knee = 3.0, Drive = 0.36, OutTrim = 0.80 };
    /// <summary>PRESENCE is wired to channels 3 and 4; the fixed amount on 1 and 2. DEPTH out and in.</summary>
    public const double LowPresence = 0.45, DepthOut = 0.1, DepthIn = 0.9;

    readonly double fs;
    readonly HiGain.Stage v1a, v1b, v2a, v2b, v3a, v3b, v4a;
    readonly ToneStack lowTone, highTone, shiftTone;
    Biquad bright, preLow, preMid, scoop, body;
    OnePole tight, smooth, dc;
    double gain = -1, drive = 1, trim = 1;
    int ch;
    Knobs? last;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Ibis(double fs)
    {
        this.fs = fs;
        // Vb, Rp, Rk, Ck, Ro, Cc, Rs, Rg, Rgs, Cm, PlateLp
        v1a = new(fs, new(340, 100e3, 1.5e3, 1e-6, 10e3, 0, 0, 1e6, 33e3, 130e-12, 0));
        var behindPot = new HiGain.Circuit(340, 100e3, 1.8e3, 1e-6, 40e3, 22e-9, GainSeries, GainPot, 0, 120e-12, 0);
        v1b = new(fs, behindPot);                                                                 // channels 1 and 2, behind GAIN
        v2a = new(fs, behindPot with { Rk = 2.7e3, Ck = 0.68e-6, Rs = 820e3, Rg = 82e3, Cm = 100e-12 });    // channel 2's second
        v2b = new(fs, behindPot with { Ck = 0.68e-6 });                                           // channels 3 and 4, behind GAIN
        v3a = new(fs, behindPot with { Rk = 2.2e3, Ck = 0.47e-6, Rs = 1e6, Rg = 150e3, Cm = 100e-12 });     // channel 4's extra
        v3b = new(fs, new(340, 100e3, 22e3, 0, 40e3, 22e-9, 680e3, 330e3, 0, 20e-12, 0));         // the cold clipper
        v4a = new(fs, new(350, 220e3, 1.8e3, 1e-6, 90e3, 22e-9, 0, 330e3, 220e3, 100e-12, 0));    // drives the follower
        lowTone = new ToneStack(fs, LowStack);
        highTone = new ToneStack(fs, HighStack);
        shiftTone = new ToneStack(fs, ShiftStack);
        dc.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        foreach (var s in new[] { v1a, v1b, v2a, v2b, v3a, v3b, v4a }) s.Reset();
        bright.Reset(); preLow.Reset(); preMid.Reset(); scoop.Reset(); body.Reset(); tight.Reset(); smooth.Reset(); dc.Reset();
        gain = -1; last = null;
    }

    /// <summary>A GAIN pot's divider with a bright cap from its top to its wiper, normalised to 1 at DC.</summary>
    static void SetBright(ref Biquad b, double fs, double r1, double r2, double c)
    {
        double t = r1 * c, lim = (r1 + r2) / (r1 + r2 + GainSeries);
        b.Analog(fs, r1 + r2, (r1 + r2) * t, 0, r1 + r2, (r2 + (1 - lim) * r1 + 0.12 * r1) * t, 0);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples: the selected channel (0..3) and its settings.</summary>
    public void Set(int c, Knobs k, int n, double baseRate)
    {
        bool switched = c != ch || last == null;
        if (c != ch) { gain = -1; ch = c; }
        double prev = gain;
        gain = prev < 0 ? k.Gain : prev + (1 - Math.Exp(-n / (baseRate * 0.02))) * (k.Gain - prev);
        if (switched || last?.Bright != k.Bright || Math.Abs(gain - prev) > 1e-7)
        {
            double w = Math.Max(Math.Pow(Math.Clamp(gain, 0, 1), Taper[c]), 0.001);
            double r1 = (1 - w) * GainPot, r2 = w * GainPot;
            (c < 2 ? v1b : v2b).SetInput(GainSeries + r1, r2);
            SetBright(ref bright, fs, r1, r2, BrightCap[c, k.Bright]);
        }
        if (!switched && last == k) return;
        last = k;
        if (c < 2)
        {
            lowTone.Set(k.Treble, k.Middle, k.Bass);
            int e = c == 0 ? k.PreEq : 0;
            preLow.LowShelf(fs, 220, PreEqs[e, 0]);
            preMid.Peak(fs, 1300, 0.7, PreEqs[e, 1]);
            scoop.Peak(fs, 480, 0.8, c == 0 && k.Scoop ? -7 : 0);
            body.LowShelf(fs, BodyHz, LowBody[c]);
            return;
        }
        var m = Leads[c - 2, k.Modern ? 1 : 0];
        var g = Modes[c - 2, k.Mode];
        drive = g.Drive * (k.Boost ? BoostGain : 1);
        trim = m.Trim * g.Trim;
        (k.Shift ? shiftTone : highTone).Set(k.Treble, k.Middle, k.Bass);
        tight.SetLowPass(fs, m.Tight * g.Tight);
        smooth.SetLowPass(fs, m.Smooth * g.Smooth);
        // (the shunt that makes the divider pass g.Pad as much)
        double q = m.PadG / (m.PadS + m.PadG) * g.Pad;
        v3b.SetInput(m.PadS, m.PadS * q / (1 - q));
        body.LowShelf(fs, BodyHz, m.Body);
        scoop.Peak(fs, 620, 0.7, m.Mids + g.Mids);
    }

    /// <summary>The cathode follower: as its grid is pushed up it loads the stage before it, which rounds the peaks on that side.</summary>
    static double Follower(double v)
    {
        const double Knee = 30, Span = 110;
        if (v <= Knee) return v;
        double d = v - Knee;
        return Knee + d / (1 + d / Span);
    }

    /// <summary>One oversampled sample, in volts at the input jack, to the level the VOLUME expects (after the tone stack).</summary>
    public double Process(double v)
    {
        var k = last ?? default;
        v = v1a.Process(v);
        if (ch < 2)
        {
            v = v1b.Process(bright.Process(preMid.Process(preLow.Process(v))));
            if (ch == 1) v = Follower(v2a.Process(v));
            v = lowTone.Process(dc.HighPass(v) * OutScale) * StackMakeup;
            return body.Process(scoop.Process(v)) * LowTrim[ch];
        }
        v = v2b.Process(bright.Process(tight.HighPass(v) * drive));
        if (ch == 3) v = v3a.Process(v);
        v = Follower(v4a.Process(smooth.LowPass(v3b.Process(v))));
        v = (k.Shift ? shiftTone : highTone).Process(dc.HighPass(v) * OutScale) * StackMakeup;
        return body.Process(scoop.Process(v)) * trim;
    }
}
