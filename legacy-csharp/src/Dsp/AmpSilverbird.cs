using System;

namespace Jwala.Dsp;

/// <summary>
/// The SILVERBIRD head: a three-channel 100 W head in the Dual Rectifier family. Channel 1 is CLEAN / PUSHED, channels 2
/// and 3 are RAW / VINTAGE / MODERN, and every channel has its own GAIN, TREBLE, MID, BASS, PRESENCE and MASTER. A port
/// of rust/src/dsp/amp_silverbird.rs, which describes the circuit. The stages are LEAD II's circuit-level triodes
/// (HiGain.Stage); the power amp and its switches are Voice, the MASTERs are in AmpEngine.
/// </summary>
public sealed class Silverbird
{
    const double OutScale = 1.0 / 150.0, GainPot = 1e6, GainSeries = 220e3, StackMakeup = 3.2, PushedPad = 1.0;
    /// <summary>Tone stacks: treble, bass, mid pots, slope, treble, bass, mid caps. Channel 1's 100k MID pot lets it add gain.</summary>
    static readonly double[] CleanStack = { 250e3, 250e3, 100e3, 100e3, 250e-12, 100e-9, 47e-9 };
    static readonly double[] LeadStack = { 250e3, 1e6, 25e3, 47e3, 500e-12, 22e-9, 22e-9 };
    const double SpongyPower = 95.0 / 120.0, SpongyPreamp = 0.86;
    public const int Clean = 0, Pushed = 1, Raw = 0, Vintage = 1, Modern = 2;

    /// <summary>One mode of channels 2 and 3: extra resistance ahead of the GAIN pot, bass cut ahead of the clipping
    /// (Hz), the cold clipper's divider, the low-pass after it (Hz), level, and the lows put back after the clipping (dB).</summary>
    readonly record struct Lead(double Series, double Tight, double PadS, double PadG, double Smooth, double Trim, double Body);
    static readonly Lead[] Leads =
    {
        new(1.5e6, 45, 2.2e6, 100e3, 6000, 1.25, 4.5),
        new(0, 60, 680e3, 330e3, 2700, 0.95, 5),
        new(0, 110, 680e3, 330e3, 6500, 1.1, 6),
    };
    static readonly double[] BrightCap = { 80e-12, 150e-12 };
    /// <summary>Channel 1: CLEAN's and PUSHED's level, its bright cap, and its body shelf (dB).</summary>
    static readonly double[] CleanTrim = { 2.4, 1.4 };
    const double CleanCap = 47e-12, CleanBody = 5, BodyHz = 190;

    /// <summary>One channel's preamp settings: knobs 0..1 and its mode.</summary>
    public readonly record struct Knobs(double Gain, double Treble, double Mid, double Bass, double Presence, int Mode, bool Spongy);
    /// <summary>A channel's power amp switches: MODERN (little feedback), 50 WATT, valve rectifier, SPONGY mains.</summary>
    public readonly record struct Power(bool Modern, bool Half, bool Tube, bool Spongy);

    /// <summary>Four 6L6s with less feedback round them than LEAD II's, and the same amp with EL34s fitted.</summary>
    public static readonly Voicing Recto6L6 = Voicing.LeadII with { Feedback = 0.38, SpkRes = 1.9, SpkResHz = 92, SpkRise = 1.5, Sag = 0.09, Knee = 3.6, Drive = 0.62 };
    public static readonly Voicing RectoEL34 = Voicing.EL34 with { Feedback = 0.30, OtHz = 14000, SpkRes = 2.0, SpkResHz = 92, Drive = 0.36, SpkRise = 2.0, OutTrim = 0.72 };

    /// <summary><paramref name="b"/> with a channel's switches thrown (see PowerAmp.Rewire).</summary>
    public static Voicing Voice(Voicing b, Power p)
    {
        const double ModernHold = 1.15;
        double feedback = b.Feedback, drive = b.Drive, load = b.Load, sag = b.Sag, trim = b.OutTrim, knee = b.Knee;
        if (p.Modern) { drive *= 1 - b.Feedback * ModernHold; feedback = 0.03; }
        if (p.Half) { load *= 0.70; drive *= 1.25; sag *= 0.75; trim *= 0.92; }
        if (p.Tube) { sag *= 2.3; knee = Math.Max(knee * 0.8, 2.0); trim *= 0.96; }
        if (p.Spongy) { drive /= SpongyPower; trim *= SpongyPower; sag *= 1.3; }
        return b with { Feedback = feedback, Drive = drive, Load = load, Sag = sag, OutTrim = trim, Knee = knee };
    }

    readonly double fs;
    readonly HiGain.Stage v1a, v1b, v2aPushed, v2a, v2b, v3a;
    readonly ToneStack cleanTone, leadTone;
    Biquad cleanBright, leadBright, presence, body;
    OnePole tight, smooth, dc;
    double gain = -1, supply = 1;
    int ch;
    Knobs? last;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Silverbird(double fs)
    {
        this.fs = fs;
        // Vb, Rp, Rk, Ck, Ro, Cc, Rs, Rg, Rgs, Cm, PlateLp
        v1a = new(fs, new(360, 220e3, 1.8e3, 1e-6, 10e3, 0, 0, 1e6, 68e3, 130e-12, 0));
        var behindPot = new HiGain.Circuit(350, 100e3, 1.8e3, 1e-6, 49e3, 22e-9, GainSeries, GainPot, 0, 120e-12, 0);
        v1b = new(fs, behindPot with { Rk = 1.5e3, Ck = 4.7e-6, Rs = 0, Rgs = 10e3, Cm = 100e-12 });
        v2aPushed = new(fs, behindPot with { Rs = 1e6, Rg = 82e3 });
        v2a = new(fs, behindPot);
        v2b = new(fs, new(350, 100e3, 39e3, 0, 40e3, 22e-9, 470e3, 1e6, 0, 20e-12, 0));
        v3a = new(fs, new(360, 220e3, 1.8e3, 1e-6, 98e3, 22e-9, 0, 330e3, 220e3, 100e-12, 0));
        cleanTone = new ToneStack(fs, CleanStack);
        leadTone = new ToneStack(fs, LeadStack);
        dc.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        foreach (var s in new[] { v1a, v1b, v2aPushed, v2a, v2b, v3a }) s.Reset();
        cleanBright.Reset(); leadBright.Reset(); presence.Reset(); body.Reset(); tight.Reset(); smooth.Reset(); dc.Reset();
        gain = -1; last = null;
    }

    /// <summary>A GAIN pot's divider with a bright cap from its top to its wiper, normalised to 1 at DC.</summary>
    static void Bright(ref Biquad b, double fs, double r1, double r2, double c)
    {
        double t = r1 * c, lim = (r1 + r2) / (r1 + r2 + GainSeries);
        b.Analog(fs, r1 + r2, (r1 + r2) * t, 0, r1 + r2, (r2 + (1 - lim) * r1 + 0.12 * r1) * t, 0);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples: the selected channel (0..2) and its settings.</summary>
    public void Set(int c, Knobs k, int n, double baseRate)
    {
        bool switched = c != ch || last?.Mode != k.Mode;
        if (c != ch) { gain = -1; ch = c; }
        double prev = gain;
        gain = prev < 0 ? k.Gain : prev + (1 - Math.Exp(-n / (baseRate * 0.02))) * (k.Gain - prev);
        if (switched || Math.Abs(gain - prev) > 1e-7)
        {
            double w = Math.Max(Math.Pow(Math.Clamp(gain, 0, 1), c == 0 ? 2.2 : 2.8), 0.001);
            double r1 = (1 - w) * GainPot, r2 = w * GainPot;
            if (c == 0) { v1b.SetInput(r1, r2); Bright(ref cleanBright, fs, r1, r2, CleanCap); }
            else { v2a.SetInput(GainSeries + Leads[k.Mode].Series + r1, r2); Bright(ref leadBright, fs, r1, r2, BrightCap[c - 1]); }
        }
        if (!switched && last == k) return;
        last = k;
        supply = k.Spongy ? SpongyPreamp : 1;
        // the MID pot is an ordinary mid control to noon, then opens up into a gain boost
        if (c == 0) cleanTone.Set(k.Treble, Math.Pow(k.Mid, 2), k.Bass);
        else
        {
            var m = Leads[k.Mode];
            leadTone.Set(k.Treble, k.Mid, k.Bass);
            tight.SetLowPass(fs, m.Tight);
            smooth.SetLowPass(fs, m.Smooth);
            v2b.SetInput(m.PadS, m.PadG);
        }
        presence.HighShelf(fs, 3200, c > 0 && k.Mode == Modern ? -10 + 14 * k.Presence : 0);
        body.LowShelf(fs, BodyHz, c == 0 ? CleanBody : Leads[k.Mode].Body);
    }

    /// <summary>The cathode follower: as its grid is pushed up it loads V3A's plate, which rounds the peaks on that side.</summary>
    static double Follower(double v)
    {
        const double Knee = 25, Span = 95;
        if (v <= Knee) return v;
        double d = v - Knee;
        return Knee + d / (1 + d / Span);
    }

    /// <summary>One oversampled sample, in volts at the input jack, to the level MASTER expects (after the tone stack).</summary>
    public double Process(double v)
    {
        int mode = last?.Mode ?? 0;
        // a lower supply shrinks every curve by the same factor in both directions
        v = v1a.Process(v / supply);
        if (ch == 0)
        {
            if (mode == Pushed) v = -v2aPushed.Process(v) * PushedPad;
            v = cleanTone.Process(v);
            return body.Process(dc.HighPass(v1b.Process(cleanBright.Process(v)))) * OutScale * CleanTrim[mode] * supply;
        }
        v = v2a.Process(leadBright.Process(tight.HighPass(v)));
        v = Follower(v3a.Process(smooth.LowPass(v2b.Process(v))));
        v = leadTone.Process(dc.HighPass(v) * OutScale) * StackMakeup;
        return body.Process(presence.Process(v)) * Leads[mode].Trim * supply;
    }
}
