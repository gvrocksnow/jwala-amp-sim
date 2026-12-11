using System;

namespace Jwala.Dsp;

/// <summary>
/// The MYNA head: a two-channel 100 W lead head in the SLO-100 family. Its preamp is the LEAD II channel's
/// circuit-level preamp (HiGain), which already models that family's overdrive channel, with the NORMAL channel built
/// round it from the same triode stages. A port of rust/src/dsp/amp_myna.rs.
///
/// Signal path, as in the original circuit family:
/// - One 12AX7 input stage feeds both channels: LEAD II's own (HiGain.Input).
/// - NORMAL: a 470 pF BRIGHT cap across the top of the 1M NORMAL GAIN pot (a treble lift that fades as the pot
///   comes up), then one gain stage with a partly bypassed cathode, so it stays clean low down and breaks up near
///   the top. CRUNCH switches in one more stage behind it: a 10k unbypassed cathode puts it on the cold side, so it
///   clips one side early.
/// - OVERDRIVE: LEAD II's GAIN pot and the four stages behind it (HiGain.Rest), unchanged.
/// - Both channels share one tone stack (ToneStack.SLO), after which each channel's VOLUME is its own master. Then
///   the MASTER and LEAD II's power amp, PRESENCE and DEPTH in its loop (in AmpEngine).
/// </summary>
public sealed class Myna
{
    /// <summary>Plate swing of the NORMAL channel's last stage (volts) -> the level the tone stack expects.</summary>
    const double OutScale = 1.0 / 150.0;
    /// <summary>The NORMAL GAIN pot, and the BRIGHT cap across the part of it above the wiper.</summary>
    const double GainPot = 1e6, CBright = 470e-12;
    /// <summary>The NORMAL channel's level, clean and with CRUNCH, against the OVERDRIVE channel's.</summary>
    const double CleanTrim = 1.0, CrunchTrim = 1.0;

    readonly double fs;
    /// <summary>LEAD II's preamp: the shared input stage and the OVERDRIVE channel.</summary>
    readonly HiGain hg;
    readonly HiGain.Stage normal, crunch;
    /// <summary>The BRIGHT cap round the NORMAL GAIN pot, as a correction on the resistive divider (flat when off).</summary>
    Biquad bright;
    OnePole dc;
    double gain = -1;
    int lastBright = -1;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Myna(double fs)
    {
        this.fs = fs;
        hg = new HiGain(fs);
        normal = new HiGain.Stage(fs, new(350, 100e3, 1.5e3, 1e-6, 49e3, 22e-9, 0, GainPot, 0, 120e-12, 0));
        crunch = new HiGain.Stage(fs, new(350, 100e3, 10e3, 0, 40e3, 22e-9, 470e3, 1e6, 0, 40e-12, 5500));
        dc.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        hg.Reset(); bright.Reset(); normal.Reset(); crunch.Reset(); dc.Reset();
        gain = -1; lastBright = -1;
    }

    void SetGainPot(double w, bool brightOn)
    {
        double r1 = (1 - w) * GainPot, r2 = w * GainPot;
        normal.SetInput(r1, r2);
        if (brightOn)
        {
            // Z1 = r1 || C, H = r2 / (Z1 + r2), divided by H at DC
            double t = r1 * CBright;
            bright.Analog(fs, r1 + r2, (r1 + r2) * t, 0, r1 + r2, r2 * t, 0);
        }
        else bright.Analog(fs, 1, 0, 0, 1, 0, 0);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples; knobs 0..1.</summary>
    public void Set(double normalGain, double overdriveGain, bool brightOn, bool odBright, int n, double baseRate)
    {
        // the OVERDRIVE channel's GAIN pot and BRIGHT shelf are LEAD II's (NORMAL's BRIGHT is the cap on its own pot)
        hg.Set(overdriveGain, odBright, n, baseRate);
        double prev = gain;
        gain = prev < 0 ? normalGain : prev + (1 - Math.Exp(-n / (baseRate * 0.02))) * (normalGain - prev);
        int b = brightOn ? 1 : 0;
        if (Math.Abs(gain - prev) > 1e-7 || lastBright != b)
        {
            lastBright = b;
            SetGainPot(Math.Max(Math.Pow(Math.Clamp(gain, 0, 1), 2.2), 0.0005), brightOn);
        }
    }

    /// <summary>One oversampled sample, in volts at the input jack: the selected channel at the level the tone
    /// stack expects.</summary>
    public double Process(double v, bool overdrive, bool crunchOn)
    {
        v = hg.Input(v);
        if (overdrive) return hg.Rest(v);
        v = normal.Process(bright.Process(v));
        double trim = CleanTrim;
        if (crunchOn) { v = crunch.Process(v); trim = CrunchTrim; }
        return dc.HighPass(v) * OutScale * trim;
    }
}
