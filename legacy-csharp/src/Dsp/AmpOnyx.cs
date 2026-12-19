using System;

namespace Jwala.Dsp;

/// <summary>
/// The ONYX head: a two-channel head in the Mark IIC+ family. RHYTHM and LEAD share VOLUME 1 and one set of tone controls
/// that sit ahead of the clipping; LEAD adds two cascaded stages between LEAD DRIVE and LEAD MASTER; a five-band EQ sits
/// behind it all, just before the power amp. A port of rust/src/dsp/amp_onyx.rs, which describes the circuit. The stages
/// are LEAD II's circuit-level triodes (HiGain.Stage); the MASTER, the spring tank and the power amp are in AmpEngine.
/// </summary>
public sealed class Onyx
{
    const double OutScale = 1.0 / 150.0, Pot = 1e6;
    /// <summary>Tone stack: treble, bass, mid pots, slope, treble, bass, mid caps; and with TREBLE's SHIFT pulled.</summary>
    static readonly double[] Stack = { 250e3, 250e3, 10e3, 150e3, 250e-12, 100e-9, 47e-9 };
    static readonly double[] ShiftStack = { 250e3, 250e3, 10e3, 150e3, 750e-12, 100e-9, 47e-9 };
    /// <summary>BASS's SHIFT: lows put in early, ahead of VOLUME 1. MASTER's DEEP: lows put in behind the clipping.</summary>
    const double BassShiftHz = 85, BassShiftDb = 7, DeepHz = 110, DeepDb = 6;
    /// <summary>BRIGHT's cap over VOLUME 1, and the resistance feeding that pot.</summary>
    const double BrightCap = 180e-12, VolumeFeed = 150e3;
    /// <summary>LEAD MASTER's BRIGHT: a shelf on the lead channel's upper harmonics.</summary>
    const double LeadBrightHz = 2600, LeadBrightDb = 6;
    /// <summary>Resistor ahead of LEAD DRIVE, the divider into the second lead stage, and the low-passes after the two.</summary>
    const double DriveSeries = 470e3, LeadPadS = 220e3, LeadPadG = 220e3, LeadLp1 = 9000, LeadLp2 = 6800;
    /// <summary>What reaches the mixer stage's grid from each channel, and the channels' levels behind it.</summary>
    const double RhythmMix = 1.0 / 28, LeadMix = 1.0 / 130, RhythmTrim = 2.6, LeadTrim = 1.6;
    /// <summary>Body put back behind the clipping (dB): the tone stack is ahead of it, so both channels clip a lean signal.</summary>
    const double BodyHz = 280, RhythmBody = 3, LeadBody = 5.5;

    public const int Bands = 5;
    public static readonly double[] BandHz = { 80, 240, 750, 2200, 6600 };
    const double BandQ = 0.85;
    public const double BandDb = 12;

    /// <summary>The head's settings: knobs 0..1 (EQ bands 0.5 = flat) and the pulls. EqOn is the EQ toggle resolved for the channel.</summary>
    public readonly record struct Knobs(double Volume, double Treble, double Bass, double Middle, double LeadDrive, double LeadMaster,
        double E0, double E1, double E2, double E3, double E4, bool Lead, bool Bright, bool TrebleShift, bool BassShift, bool Deep, bool LeadBright, bool EqOn);

    /// <summary>The power amp, SIMUL: 6L6s held by a moderate loop, big and tight. CLASS A: the two outer valves alone, biased
    /// hot with next to no loop, so they give way earlier and more smoothly.</summary>
    public static readonly Voicing Simul = Voicing.LeadII with { Feedback = 0.55, SpkRes = 1.8, SpkResHz = 95, SpkRise = 1.7, Sag = 0.08, Knee = 3.4, Drive = 0.80, PresenceHz = 1500, OtHz = 16000 };
    public static readonly Voicing ClassA = Voicing.LeadII with { Bias = 46, Cutoff = 60, Law = 1.4, Feedback = 0.28, Load = 0.80, SpkRes = 2.1, SpkResHz = 95, SpkRise = 1.7, Sag = 0.15, Knee = 2.3, Drive = 0.72, OutTrim = 0.66, PresenceHz = 1500, OtHz = 13000 };

    readonly double fs;
    readonly HiGain.Stage v1a, v1b, v3b, v4a, v2a;
    readonly ToneStack tone, toneShift;
    Biquad bright, bassShift, leadBright, deep, body;
    readonly Biquad[] eq = new Biquad[Bands];
    OnePole lp1, lp2, dc;
    double vol = -1, drive = -1, lm = 0, lmT = 0;
    readonly double lmK;
    readonly double[] eqDb = new double[Bands];
    bool eqLive;
    Knobs? last;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Onyx(double fs)
    {
        this.fs = fs;
        // Vb, Rp, Rk, Ck, Ro, Cc, Rs, Rg, Rgs, Cm, PlateLp
        v1a = new(fs, new(380, 150e3, 1.5e3, 22e-6, 10e3, 0, 0, 1e6, 10e3, 130e-12, 0));
        v1b = new(fs, new(380, 100e3, 1.5e3, 22e-6, 60e3, 22e-9, 0, Pot, 0, 110e-12, 0));
        v3b = new(fs, new(370, 82e3, 1.5e3, 2.2e-6, 40e3, 22e-9, DriveSeries, Pot, 0, 110e-12, 0));
        v4a = new(fs, new(370, 274e3, 3.3e3, 0.22e-6, 35e3, 22e-9, LeadPadS, LeadPadG, 0, 90e-12, 0));
        v2a = new(fs, new(380, 120e3, 1.5e3, 2.2e-6, 50e3, 22e-9, 0, 220e3, 0, 60e-12, 0));
        tone = new ToneStack(fs, Stack);
        toneShift = new ToneStack(fs, ShiftStack);
        lp1.SetLowPass(fs, LeadLp1);
        lp2.SetLowPass(fs, LeadLp2);
        dc.SetLowPass(fs, 10);
        lmK = 1 - Math.Exp(-1 / (fs * 0.01));
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        foreach (var s in new[] { v1a, v1b, v3b, v4a, v2a }) s.Reset();
        bright.Reset(); bassShift.Reset(); leadBright.Reset(); deep.Reset(); body.Reset(); lp1.Reset(); lp2.Reset(); dc.Reset();
        for (int i = 0; i < Bands; i++) eq[i].Reset();
        vol = drive = -1; last = null;
    }

    static double Db(double db) => Math.Pow(10, db / 20);

    /// <summary>Once per block of <paramref name="n"/> base-rate samples.</summary>
    public void Set(Knobs k, int n, double baseRate)
    {
        bool fresh = last == null, switched = fresh || last?.Lead != k.Lead;
        double a = 1 - Math.Exp(-n / (baseRate * 0.02));
        double pv = vol, pd = drive;
        vol = pv < 0 ? k.Volume : pv + a * (k.Volume - pv);
        drive = pd < 0 ? k.LeadDrive : pd + a * (k.LeadDrive - pd);
        if (fresh || Math.Abs(vol - pv) > 1e-7 || last?.Bright != k.Bright)
        {
            double w = Math.Max(Math.Pow(Math.Clamp(vol, 0, 1), 2.4), 0.0005), r1 = (1 - w) * Pot, r2 = w * Pot;
            v1b.SetInput(r1, r2);
            // the cap bridges the pot from top to wiper: a big lift low down, none at 10
            double t = r1 * BrightCap, lim = (r1 + r2) / (r1 + r2 + VolumeFeed);
            if (k.Bright) bright.Analog(fs, r1 + r2, (r1 + r2) * t, 0, r1 + r2, (r2 + (1 - lim) * r1 + 0.10 * r1) * t, 0);
            else bright.Analog(fs, 1, 0, 0, 1, 0, 0);
        }
        if (fresh || Math.Abs(drive - pd) > 1e-7)
        {
            double w = Math.Max(Math.Pow(Math.Clamp(drive, 0, 1), 3.0), 0.0005);
            v3b.SetInput(DriveSeries + (1 - w) * Pot, w * Pot);
        }
        lmT = Db(26 * (k.LeadMaster - 0.5)) * Math.Min(k.LeadMaster * 8, 1);
        if (switched) lm = lmT;

        // the EQ's faders glide; with the toggle OUT every band goes to flat
        Span<double> want = stackalloc double[] { k.E0, k.E1, k.E2, k.E3, k.E4 };
        eqLive = false;
        for (int i = 0; i < Bands; i++)
        {
            double to = k.EqOn ? BandDb * 2 * (want[i] - 0.5) : 0, was = eqDb[i];
            double now = fresh ? to : was + a * (to - was);
            if (Math.Abs(now - to) < 1e-4) now = to;
            if (fresh || now != was) eq[i].PeakMatched(fs, BandHz[i], BandQ, now);
            eqDb[i] = now;
            eqLive |= now != 0;
        }
        if (!fresh && last == k) return;
        last = k;
        (k.Lead && k.TrebleShift ? toneShift : tone).Set(k.Treble, k.Middle, k.Bass);
        bassShift.LowShelf(fs, BassShiftHz, k.BassShift ? BassShiftDb : 0);
        deep.LowShelf(fs, DeepHz, k.Deep ? DeepDb : 0);
        body.LowShelf(fs, BodyHz, k.Lead ? LeadBody : RhythmBody);
        leadBright.HighShelf(fs, LeadBrightHz, k.LeadBright ? LeadBrightDb : 0);
    }

    /// <summary>One oversampled sample, in volts at the input jack, to the preamp's output: what the reverb is fed from.</summary>
    public double Process(double v)
    {
        var k = last ?? default;
        v = v1a.Process(v);
        v = (k.Lead && k.TrebleShift ? toneShift : tone).Process(v);
        v = v1b.Process(bright.Process(bassShift.Process(v)));
        if (k.Lead)
        {
            v = lp1.LowPass(v3b.Process(v));
            v = lp2.LowPass(v4a.Process(v));
            lm += lmK * (lmT - lm);
            v = -leadBright.Process(v) * lm * LeadMix;
        }
        else v *= RhythmMix;
        v = v2a.Process(v);
        return body.Process(dc.HighPass(v)) * OutScale * (k.Lead ? LeadTrim : RhythmTrim);
    }

    /// <summary>DEEP, just ahead of the MASTER.</summary>
    public double Deepen(double v) => deep.Process(v);

    /// <summary>The graphic EQ, after the MASTER.</summary>
    public double Equalise(double v)
    {
        if (!eqLive) return v;
        for (int i = 0; i < Bands; i++) v = eq[i].Process(v);
        return v;
    }
}
