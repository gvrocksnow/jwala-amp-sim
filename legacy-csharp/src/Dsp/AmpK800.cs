using System;

namespace Jwala.Dsp;

/// <summary>
/// The KESTREL K-800 preamp: a single-channel British master-volume lead preamp of the early
/// 1980s (the 2203 circuit family), modelled at circuit level in real volts with HiGain's
/// triode stages. A port of rust/src/dsp/amp_k800.rs.
///
/// Signal path, as in the original circuit:
/// - HIGH input: the guitar through a 68k grid stopper into the first 12AX7 stage (100k plate,
///   2.7k cathode with a 0.68 uF bypass). LOW input: the same stage behind two 68k resistors, so
///   half the signal (-6 dB).
/// - 22 nF coupling, a 470k resistor with a 470 pF "treble peaker" across it, then the 1M
///   audio-taper PREAMP pot with a 1 nF bright cap from its top to the wiper. The bright cap
///   matters at low PREAMP settings (a big treble lift) and fades out as the pot comes up.
/// - The cold clipper: a 12AX7 stage with an unbypassed 10k cathode. It idles near cutoff, so it
///   clips one side early: this is where the amp's crunch and its 2nd harmonic come from.
/// - 22 nF coupling, 470k / 470k divider, then the third stage (100k plate, 820R cathode with
///   0.68 uF): it adds gain and its own, more symmetric clipping on top.
/// - DC-coupled into a cathode follower that drives the tone stack. It cuts off when the plate
///   before it swings down further than its idle current can follow into the tone stack's load,
///   so it flattens one side of the waveform hard; the other side only meets the supply.
/// - The tone stack (ToneStack.JCM800), MASTER, and the EL34 power amp (in AmpEngine).
///
/// The panel's BRIGHT mini toggle adds a treble lift after the first stage (+5 dB above about
/// 2.2 kHz), as on the Jwala head.
/// </summary>
public sealed class K800
{
    /// <summary>Plate swing of the cathode follower (volts) -> the level the tone stack and power amp expect.</summary>
    const double OutScale = 1.0 / 150.0;
    // PREAMP pot, the attenuator resistor in series with it, the treble peaker across that resistor,
    // and the bright cap across the top of the pot.
    const double Pot = 1e6, Rs = 470e3, CPeaker = 470e-12, CBright = 1e-9;
    // Cathode follower: how far the plate before it can fall (volts) before the follower cuts off,
    // and how far it can rise before it meets the supply.
    const double CfDown = 75, CfUp = 110;

    /// <summary>Smooth limit of <paramref name="x"/> to <paramref name="lim"/>, sharpness <paramref name="p"/>.</summary>
    static double Knee(double x, double lim, double p)
    {
        double r = Math.Abs(x / lim);
        return x / Math.Pow(1 + Math.Pow(r, p), 1 / p);
    }

    readonly double fs;
    readonly HiGain.Stage[] stages;
    /// <summary>The peaker and bright caps around the PREAMP pot, as a correction on top of the plain
    /// resistive divider the second stage's input network already models.</summary>
    Biquad caps;
    /// <summary>The BRIGHT switch's shelf after the first stage.</summary>
    Biquad bright;
    bool? lastBright;
    OnePole dc;
    /// <summary>Smoothed PREAMP knob, -1 until first set.</summary>
    double gain = -1;
    /// <summary>Input level: 1 for HIGH, 0.5 for LOW.</summary>
    double input = 1;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public K800(double fs)
    {
        this.fs = fs;
        HiGain.Circuit[] circuits =
        {
            // first stage: the guitar straight into the grid through the 68k stopper, 1M to ground
            new(300, 100e3, 2.7e3, 0.68e-6, 10e3, 0, 0, 1e6, 68e3, 110e-12, 0),
            // cold clipper, behind the 470k and the PREAMP pot (Set replaces rs and rg)
            new(300, 100e3, 10e3, 0, 38e3, 22e-9, Rs, Pot, 0, 20e-12, 0),
            // third stage, behind the 470k / 470k divider; its plate drives the cathode follower
            new(310, 100e3, 820, 0.68e-6, 91e3, 22e-9, 470e3, 470e3, 0, 110e-12, 0),
        };
        stages = Array.ConvertAll(circuits, c => new HiGain.Stage(fs, c));
        dc.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the amp is selected).</summary>
    public void Reset()
    {
        foreach (var s in stages) s.Reset();
        caps.Reset(); bright.Reset(); dc.Reset();
        gain = -1;
    }

    /// <summary>The divider into the cold clipper with the wiper <paramref name="w"/> (0..1) along the pot:
    /// the stage's resistive input network, and caps set to the ratio between the network with its two
    /// caps and without them.</summary>
    void SetPot(double w)
    {
        double r1 = (1 - w) * Pot, r2 = w * Pot;
        stages[1].SetInput(Rs + r1, r2);
        // Z1 = (Rs || CPeaker) + (r1 || CBright), H = r2 / (Z1 + r2); divided by H at DC
        double a = Rs * CPeaker, b = r1 * CBright, total = Rs + r1 + r2;
        caps.Analog(fs, total, total * (a + b), total * a * b, total, r2 * (a + b) + Rs * b + r1 * a, r2 * a * b);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples: the PREAMP knob (0..1), the input
    /// jack and BRIGHT.</summary>
    public void Set(double gainKnob, bool lowInput, bool brightOn, int n, double baseRate)
    {
        input = lowInput ? 0.5 : 1.0;
        if (lastBright != brightOn)
        {
            lastBright = brightOn;
            bright.HighShelf(fs, 2200, brightOn ? 5 : 0);
        }
        double prev = gain;
        if (prev < 0) gain = gainKnob;
        else gain += (1 - Math.Exp(-n / (baseRate * 0.02))) * (gainKnob - prev);
        // audio-taper pot: the wiper's share of the track
        if (Math.Abs(gain - prev) > 1e-7) SetPot(Math.Max(Math.Pow(Math.Clamp(gain, 0, 1), 2.2), 0.002));
    }

    /// <summary>One oversampled sample, in volts at the input jack; the result is at the level the tone
    /// stack expects.</summary>
    public double Process(double v)
    {
        v = stages[0].Process(v * input);
        v = stages[1].Process(caps.Process(bright.Process(v)));
        v = stages[2].Process(v);
        // cathode follower: cuts off hard on the way down, soft against the supply on the way up
        v = v < 0 ? Knee(v, CfDown, 6) : Knee(v, CfUp, 2.5);
        return dc.HighPass(v) * OutScale;
    }
}
