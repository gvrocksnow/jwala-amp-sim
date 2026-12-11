using System;

namespace Jwala.Dsp;

/// <summary>
/// The NIGHTJAR head: a three-channel 100 W head in the 5150III family (four 6L6s). Every channel is complete in
/// itself: its own GAIN, LOW / MID / HIGH, VOLUME and PRESENCE; the head has no master and no resonance. A port of
/// rust/src/dsp/amp_nightjar.rs.
///
/// Signal path, built from LEAD II's circuit-level triode stages (HiGain):
/// - One 12AX7 input stage feeds all three channels: LEAD II's own (HiGain.Input, BRIGHT off).
/// - CHANNEL 1 (clean): a 470 pF bright cap across the top of its 1M GAIN pot, then one stage with a partly bypassed
///   cathode.
/// - CHANNEL 2 (crunch): its own GAIN pot into the same kind of stage, a cold clipper behind a 1M / 47k divider, then
///   a padded recovery stage: from a light crunch low down to a high-gain rhythm sound at the top.
/// - CHANNEL 3 (lead): LEAD II's GAIN pot and four stages (HiGain.Rest), with the bass taken off ahead of them (about
///   160 Hz) so low notes stay tight, and the lows put back by a shelf after them.
/// - Each channel's tone stack, VOLUME and PRESENCE are in AmpEngine.
/// </summary>
public sealed class Nightjar
{
    const double OutScale = 1.0 / 150.0;
    const double GainPot = 1e6, CBright = 470e-12;
    /// <summary>Channel levels against each other: at noon the three sit within a few dB.</summary>
    static readonly double[] Trim = { 1.2, 1.0, 0.8 };
    /// <summary>Channel 2's divider in front of its cold clipper (series, shunt).</summary>
    const double Ch2PadS = 1e6, Ch2PadG = 47e3;
    const double TightHz = 160, LowsBackDb = 6;

    readonly double fs;
    readonly HiGain hg;
    readonly HiGain.Stage ch1;
    readonly HiGain.Stage[] ch2;
    Biquad bright, lows;
    OnePole tight, dc;
    double gain1 = -1, gain2 = -1;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Nightjar(double fs)
    {
        this.fs = fs;
        hg = new HiGain(fs);
        var behindPot = new HiGain.Circuit(350, 100e3, 1.5e3, 1e-6, 49e3, 22e-9, 0, GainPot, 0, 120e-12, 0);
        ch1 = new HiGain.Stage(fs, behindPot);
        ch2 = new[]
        {
            new HiGain.Stage(fs, behindPot with { Rk = 1.8e3, Ck = 0.47e-6 }),
            new HiGain.Stage(fs, new(350, 100e3, 10e3, 0, 40e3, 22e-9, Ch2PadS, Ch2PadG, 0, 40e-12, 6000)),
            new HiGain.Stage(fs, new(360, 220e3, 1.8e3, 0.47e-6, 98e3, 22e-9, 680e3, 220e3, 220e3, 130e-12, 0)),
        };
        tight.SetLowPass(fs, TightHz);
        lows.LowShelf(fs, 250, LowsBackDb);
        dc.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        hg.Reset(); ch1.Reset();
        foreach (var s in ch2) s.Reset();
        bright.Reset(); tight.Reset(); lows.Reset(); dc.Reset();
        gain1 = gain2 = -1;
    }

    static double Smooth(double prev, double knob, int n, double baseRate) =>
        prev < 0 ? knob : prev + (1 - Math.Exp(-n / (baseRate * 0.02))) * (knob - prev);

    static (double R1, double R2) Pot(double g)
    {
        double w = Math.Max(Math.Pow(Math.Clamp(g, 0, 1), 2.2), 0.0005);
        return ((1 - w) * GainPot, w * GainPot);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples: each channel's GAIN, 0..1.</summary>
    public void Set(double g1, double g2, double g3, int n, double baseRate)
    {
        hg.Set(g3, false, n, baseRate);
        double prev = gain1;
        gain1 = Smooth(prev, g1, n, baseRate);
        if (Math.Abs(gain1 - prev) > 1e-7)
        {
            var (r1, r2) = Pot(gain1);
            ch1.SetInput(r1, r2);
            // Z1 = r1 || C, H = r2 / (Z1 + r2), divided by H at DC
            double t = r1 * CBright;
            bright.Analog(fs, r1 + r2, (r1 + r2) * t, 0, r1 + r2, r2 * t, 0);
        }
        prev = gain2;
        gain2 = Smooth(prev, g2, n, baseRate);
        if (Math.Abs(gain2 - prev) > 1e-7)
        {
            var (r1, r2) = Pot(gain2);
            ch2[0].SetInput(r1, r2);
        }
    }

    /// <summary>One oversampled sample, in volts at the input jack, through channel <paramref name="ch"/> (0..2), at
    /// the level the tone stack expects.</summary>
    public double Process(double v, int ch)
    {
        v = hg.Input(v);
        switch (ch)
        {
            case 0:
                return dc.HighPass(ch1.Process(bright.Process(v))) * OutScale * Trim[0];
            case 1:
                foreach (var s in ch2) v = s.Process(v);
                return dc.HighPass(v) * OutScale * Trim[1];
            default:
                return lows.Process(hg.Rest(tight.HighPass(v))) * Trim[2];
        }
    }
}
