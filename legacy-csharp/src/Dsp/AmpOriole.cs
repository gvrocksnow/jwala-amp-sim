using System;

namespace Jwala.Dsp;

/// <summary>
/// The ORIOLE head: a two-channel British 100 W valve head with spring reverb, after the
/// Rockerverb 100 MKIII. Its preamp is modelled at circuit level in real volts with HiGain's
/// triode stages; the spring tank (SpringTank) is a dispersive delay network. A port of
/// rust/src/dsp/amp_oriole.rs.
///
/// Signal path, as in the original circuit family:
/// - One 12AX7 input stage feeds both channels: 100k plate, 1.5k cathode fully bypassed (22 uF),
///   so the lows come through at full gain. That is a big part of the head's weight.
/// - CLEAN: a Fender-style passive TREBLE / BASS stack straight off that plate (its mid fixed, as
///   if by a resistor), then the VOLUME pot, then a recovery stage. VOLUME sets both level and how
///   hard the recovery stage is hit.
/// - DIRTY: a 22 nF coupling cap and a 470k resistor (a 330 pF treble peaker across it) into the
///   1M GAIN pot; then three more 12AX7 stages in cascade: a fat one (1.8k cathode with 2.2 uF), a
///   warm-biased clipper (an unbypassed 6.8k cathode) and a last gain stage with a plate cap rounding
///   off the fizz; DC-coupled into a cathode follower that drives the tone stack. The cascade clips
///   softly in several places rather than hard in one: thick, low-mid heavy saturation, smooth on top.
/// - The DIRTY tone stack (Dirty): a TMB network whose small mid cap puts a shallow notch up around
///   1.2 kHz, so the low mids stay full where a Marshall-style stack dips.
/// - Each channel's VOLUME is its own master. Then the spring reverb, the ATTENUATOR and four EL34s
///   with light feedback and a fixed presence (in AmpEngine). HALF power: Voicing.EL34Half.
/// </summary>
public sealed class Oriole
{
    /// <summary>Plate swing of a channel's last stage (volts) -> the level the power amp expects.</summary>
    const double OutScale = 1.0 / 150.0;
    /// <summary>GAIN pot, the resistor in series with it, and the treble peaker across that resistor.</summary>
    const double GainPot = 1e6, GainRs = 470e3, CPeaker = 330e-12;
    /// <summary>The clean VOLUME pot, and the tone stack's output impedance in front of it.</summary>
    const double VolPot = 1e6, StackOut = 40e3;
    /// <summary>Cathode follower limits, as in the K-800.</summary>
    const double CfDown = 80, CfUp = 115;
    /// <summary>The clean channel's fixed mid as a share of the pot.</summary>
    const double CleanMid = 0.68;
    /// <summary>Clean channel tone stack: Fender-style values.</summary>
    public static readonly double[] Clean = { 250e3, 250e3, 10e3, 100e3, 250e-12, 100e-9, 47e-9 };
    /// <summary>Dirty channel tone stack: 250k treble, 1M bass, 25k mid, 33k slope, 470 pF, 22 nF and a 10 nF mid cap.</summary>
    public static readonly double[] Dirty = { 250e3, 1e6, 25e3, 33e3, 470e-12, 22e-9, 10e-9 };

    static double Knee(double x, double lim, double p)
    {
        double r = Math.Abs(x / lim);
        return x / Math.Pow(1 + Math.Pow(r, p), 1 / p);
    }

    readonly double fs;
    readonly HiGain.Stage input, clean;
    readonly HiGain.Stage[] dirty;
    readonly ToneStack cleanStack, dirtyStack;
    Biquad peaker;
    OnePole dcClean, dcDirty;
    double gain = -1, volume = -1;

    /// <param name="fs">The rate Process is called at (the oversampled rate).</param>
    public Oriole(double fs)
    {
        this.fs = fs;
        input = new HiGain.Stage(fs, new(290, 100e3, 1.5e3, 22e-6, 10e3, 0, 0, 1e6, 34e3, 110e-12, 0));
        clean = new HiGain.Stage(fs, new(290, 100e3, 1.5e3, 22e-6, StackOut, 22e-9, 0, VolPot, 0, 110e-12, 0));
        dirty = new[]
        {
            new HiGain.Stage(fs, new(290, 100e3, 1.8e3, 2.2e-6, 38e3, 22e-9, GainRs, GainPot, 0, 160e-12, 0)),
            new HiGain.Stage(fs, new(300, 100e3, 6.8e3, 0, 38e3, 22e-9, 470e3, 220e3, 0, 60e-12, 0)),
            new HiGain.Stage(fs, new(310, 100e3, 1.5e3, 0, 70e3, 22e-9, 470e3, 220e3, 0, 120e-12, 6500)),
        };
        cleanStack = new ToneStack(fs, Clean);
        dirtyStack = new ToneStack(fs, Dirty);
        dcClean.SetLowPass(fs, 10);
        dcDirty.SetLowPass(fs, 10);
    }

    /// <summary>Back to the no-signal operating point (called when the head is selected).</summary>
    public void Reset()
    {
        input.Reset(); clean.Reset();
        foreach (var s in dirty) s.Reset();
        peaker.Reset(); dcClean.Reset(); dcDirty.Reset();
        gain = -1; volume = -1;
    }

    void SetGainPot(double w)
    {
        double r1 = (1 - w) * GainPot, r2 = w * GainPot;
        dirty[0].SetInput(GainRs + r1, r2);
        double a = GainRs * CPeaker, total = GainRs + r1 + r2;
        peaker.Analog(fs, total, total * a, 0, total, (r1 + r2) * a, 0);
    }

    /// <summary>Once per block of <paramref name="n"/> base-rate samples; every knob 0..1.</summary>
    public void Set(double cleanVolume, double cleanTreble, double cleanBass, double gainKnob, double bass, double middle, double treble, int n, double baseRate)
    {
        double glide = 1 - Math.Exp(-n / (baseRate * 0.02));
        bool Step(ref double cur, double to)
        {
            double prev = cur;
            cur = prev < 0 ? to : prev + glide * (to - prev);
            return Math.Abs(cur - prev) > 1e-7;
        }
        // audio-taper pots; GAIN is a steep log pot, so the first third of its turn covers the edge of breakup
        if (Step(ref gain, gainKnob)) SetGainPot(Math.Max(Math.Pow(Math.Clamp(gain, 0, 1), 3.0), 0.0005));
        if (Step(ref volume, cleanVolume))
        {
            double w = Math.Max(Math.Pow(Math.Clamp(volume, 0, 1), 2.2), 0.0005);
            clean.SetInput((1 - w) * VolPot, w * VolPot);
        }
        cleanStack.Set(cleanTreble, CleanMid, cleanBass);
        dirtyStack.Set(treble, middle, bass);
    }

    /// <summary>One oversampled sample, in volts at the input jack: the selected channel's output at the
    /// level the power amp expects, before its VOLUME (dirty) or after it (clean).</summary>
    public double Process(double v, bool isDirty)
    {
        v = input.Process(v);
        if (isDirty)
        {
            v = dirty[0].Process(peaker.Process(v));
            v = dirty[1].Process(v);
            v = dirty[2].Process(v);
            v = v < 0 ? Knee(v, CfDown, 5) : Knee(v, CfUp, 2.5);
            return dirtyStack.Process(dcDirty.HighPass(v)) * OutScale;
        }
        v = clean.Process(cleanStack.Process(v));
        return dcClean.HighPass(v) * OutScale;
    }
}

/// <summary>A long-decay three-spring tank with its 12AT7 driver and recovery, at the base sample rate. Each
/// spring is a delay with dispersive all-passes and loss in its loop, so every return is smeared into a chirp.</summary>
public sealed class SpringTank
{
    sealed class Spring
    {
        const int Dispersion = 80;
        const double ApA = 0.62;
        readonly double[] line, ap = new double[Dispersion];
        readonly int len;
        readonly double g;
        int pos;
        OnePole lp, hp;

        public Spring(double fs, double transit, double t60)
        {
            double apDelay = Dispersion * (1 - ApA) / (1 + ApA);
            len = (int)Math.Max(transit * fs - apDelay, 16);
            line = new double[len + 1];
            double loopS = (len + apDelay) / fs;
            g = Math.Pow(10, -3 * loopS / t60);
            lp.SetLowPass(fs, 4200);
            hp.SetLowPass(fs, 120);
        }

        public void Reset() { Array.Clear(line); Array.Clear(ap); lp.Reset(); hp.Reset(); }

        public double Process(double x)
        {
            double o = line[pos];
            double v = x + hp.HighPass(lp.LowPass(o)) * g;
            for (int i = 0; i < ap.Length; i++)
            {
                double y = ApA * v + ap[i];
                ap[i] = v - ApA * y;
                v = y;
            }
            line[pos] = v;
            pos = pos == len ? 0 : pos + 1;
            return o;
        }
    }

    readonly Spring[] springs;
    OnePole driveHp, driveLp, outHp;

    public SpringTank(double fs)
    {
        const double t60 = 4.0;
        springs = new[] { new Spring(fs, 0.0331, t60), new Spring(fs, 0.0373, t60), new Spring(fs, 0.0412, t60) };
        driveHp.SetLowPass(fs, 280);
        driveLp.SetLowPass(fs, 5500);
        outHp.SetLowPass(fs, 150);
    }

    public void Reset()
    {
        foreach (var s in springs) s.Reset();
        driveHp.Reset(); driveLp.Reset(); outHp.Reset();
    }

    /// <summary>One base-rate sample of the preamp's output; returns the tank's return.</summary>
    public double Process(double x)
    {
        double d = Math.Tanh(driveLp.LowPass(driveHp.HighPass(x)) * 3.0);
        double w = 0;
        foreach (var s in springs) w += s.Process(d);
        return outHp.HighPass(w) * (1.0 / 3.0);
    }
}
