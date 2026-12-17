using System;
using System.Collections.Generic;

namespace Jwala.Dsp;

/// <summary>One input channel of the mono front end (input/gate/stomps/amp) through its cab, mic and room.
/// Two of these run when stereo input is enabled; in mono mode only the left one is used.</summary>
sealed class RigChannel
{
    static readonly (double T, double G)[] RoomL = { (0.0029, 0.55), (0.0047, -0.42), (0.0073, 0.33), (0.0109, -0.24), (0.0157, 0.17) };
    static readonly (double T, double G)[] RoomR = { (0.0034, 0.52), (0.0055, -0.40), (0.0082, 0.31), (0.0121, -0.22), (0.0171, 0.15) };

    sealed class Allpass
    {
        readonly double[] buf; int i; readonly double g;
        public Allpass(double len, double g) { buf = new double[Math.Max((int)len, 1)]; this.g = g; }
        public double Process(double x)
        {
            double d = buf[i], w = x + g * d;
            buf[i] = w;
            i = (i + 1) % buf.Length;
            return d - g * w;
        }
    }

    readonly double SampleRate;
    readonly AmpParams P;
    readonly AmpEngine amp;
    readonly SampleEffect[] monoPedals;
    readonly SampleEffect[] osPedals;
    readonly Effect[] monoSource;
    readonly Effect[] osSource;
    readonly Convolver cab = new();
    readonly Biquad[] micShelf = new Biquad[2], micLp = new Biquad[2], proximity = new Biquad[2], lowCut = new Biquad[2], highCut = new Biquad[2];
    readonly DelayLine room;
    readonly OnePole[] roomLp = new OnePole[2];
    readonly Allpass[][] roomAp;
    float lpPos = -1, lpDist = -1, lpLow = -1, lpHigh = -1;
    OnePole inHp;
    double gateEnv, gateGain, gateDet, gateAtk, gateRel, sIn, smooth;
    float[] tmp = new float[0];
    float[] dummy = new float[0];

    static SampleEffect Clone(SampleEffect e) => e switch
    {
        Compressor => new Compressor(),
        Overdrive => new Overdrive(),
        Distortion => new Distortion(),
        Fuzz => new Fuzz(),
        _ => throw new NotSupportedException("unsupported pre pedal " + e.GetType().Name),
    };

    static void Sync(Effect runtime, Effect model)
    {
        runtime.Enabled = model.Enabled;
        for (int i = 0; i < runtime.Params.Length && i < model.Params.Length; i++) runtime.Params[i].Value = model.Params[i].Value;
    }

    public RigChannel(double fs, RigModel m)
    {
        SampleRate = fs; P = m.Amp;
        var mono = new List<SampleEffect>();
        var os = new List<SampleEffect>();
        var monoSrc = new List<Effect>();
        var osSrc = new List<Effect>();
        foreach (var e in m.Pre)
        {
            var c = Clone(e);
            if (e.Slot == EffectSlot.Mono) { c.Prepare(fs); mono.Add(c); monoSrc.Add(e); }
            else if (e.Slot == EffectSlot.Oversampled) { os.Add(c); osSrc.Add(e); }
        }
        monoPedals = mono.ToArray(); monoSource = monoSrc.ToArray();
        osPedals = os.ToArray(); osSource = osSrc.ToArray();
        amp = new AmpEngine(fs, m.Amp, osPedals);
        room = new DelayLine((int)(fs * 0.02));
        for (int c = 0; c < 2; c++) roomLp[c].SetLowPass(fs, 5500);
        roomAp = new[]
        {
            new[] { new Allpass(fs * 0.0013, 0.5), new Allpass(fs * 0.0023, 0.5) },
            new[] { new Allpass(fs * 0.0017, 0.5), new Allpass(fs * 0.0029, 0.5) },
        };
        inHp.SetLowPass(fs, 25);
        gateDet = 1 - Math.Exp(-1 / (fs * 0.04));
        gateAtk = 1 - Math.Exp(-1 / (fs * 0.0008));
        gateRel = 1 - Math.Exp(-1 / (fs * 0.07));
        smooth = 1 - Math.Exp(-1 / (fs * 0.02));
    }

    public void SwapCab(PreparedIr ir) => cab.Swap(ir);
    public float GateGain => (float)gateGain;

    public static (double T, double G)[] ReflectionsL => RoomL;
    public static (double T, double G)[] ReflectionsR => RoomR;

    static double Db(double db) => Math.Pow(10, db / 20);

    static void Set(Biquad[] f, Action<Biquad[]> design) { design(f); f[1].CopyCoefs(f[0]); }

    void UpdateMic(RigModel m)
    {
        var c = m.Cab; double fs = SampleRate;
        cab.SetMic(c.MicPos.Value);
        if (c.MicPos.Value != lpPos)
        {
            lpPos = c.MicPos.Value;
            double p = lpPos;
            Set(micShelf, f => f[0].HighShelf(fs, 2500, 2.5 - 10 * p));
            Set(micLp, f => f[0].LowPass(fs, 16000 - 9000 * p, 0.7));
        }
        if (c.Distance.Value != lpDist)
        {
            lpDist = c.Distance.Value;
            double d = lpDist;
            Set(proximity, f => f[0].LowShelf(fs, 180, 3.5 - 8 * d));
        }
        if (c.LowCut.Value != lpLow) { lpLow = c.LowCut.Value; double v = lpLow; Set(lowCut, f => f[0].HighPass(fs, 20 * Math.Pow(15, v), 0.707)); }
        if (c.HighCut.Value != lpHigh) { lpHigh = c.HighCut.Value; double v = lpHigh; Set(highCut, f => f[0].LowPass(fs, Math.Min(0.45 * fs, 3000 * Math.Pow(20000 / 3000.0, v)), 0.707)); }
    }

    double Reflections((double T, double G)[] taps)
    {
        double fs = SampleRate, e = 0;
        foreach (var (t, g) in taps) e += g * room.Read(fs * t);
        return e;
    }

    /// <summary>Runs one mono input through the front end and cab, writing its stereo pair to l/r.
    /// Returns the input peak for the meter.</summary>
    public float Process(ReadOnlySpan<float> input, Span<float> l, Span<float> r, RigModel m)
    {
        int n = input.Length;
        if (tmp.Length < n) tmp = new float[n];
        if (dummy.Length < n) dummy = new float[n];
        var buf = tmp.AsSpan(0, n);
        var a = P;
        double tIn = Db(-12 + 24 * a.Input.Value);
        double gateThr = a.Gate.Value < 0.01 ? 0 : Db(-80 + 50 * a.Gate.Value);

        foreach (var (runtime, model) in Zip(monoPedals, monoSource)) Sync(runtime, model);
        foreach (var (runtime, model) in Zip(osPedals, osSource)) Sync(runtime, model);

        float inPk = 0;
        foreach (var e in monoPedals) e.Update();
        for (int i = 0; i < n; i++)
        {
            sIn += smooth * (tIn - sIn);
            double x = inHp.HighPass(input[i] * sIn);
            float ax = (float)Math.Abs(x); if (ax > inPk) inPk = ax;
            gateEnv += gateDet * (Math.Abs(x) - gateEnv);
            double gt = gateThr == 0 ? 1 : gateEnv > gateThr ? 1 : gateEnv < gateThr * 0.5 ? 0 : (gateGain > 0.5 ? 1 : 0);
            gateGain += (gt > gateGain ? gateAtk : gateRel) * (gt - gateGain);
            x *= gateGain;
            foreach (var e in monoPedals) x = e.Run(x);
            buf[i] = (float)x;
        }

        amp.Process(buf);

        bool acoustic = m.Amp.Channel == Channel.Acoustic;
        bool cabOn = m.Cab.Enabled;
        if (cabOn) UpdateMic(m);
        if (cabOn && !acoustic) cab.Process(buf, l, r);
        else { buf.CopyTo(l); buf.CopyTo(r); }
        if (cabOn)
        {
            bool micEq = acoustic || !cab.Positional;
            double roomMix = m.Cab.Distance.Value * 0.3;
            for (int i = 0; i < n; i++)
            {
                double xl = l[i], xr = r[i];
                room.Write(0.5 * (xl + xr));
                double el = Reflections(RoomL), er = Reflections(RoomR);
                for (int c = 0; c < 2; c++)
                {
                    double x = c == 0 ? xl : xr;
                    double e = roomAp[c][1].Process(roomAp[c][0].Process(roomLp[c].LowPass(c == 0 ? el : er)));
                    double y = proximity[c].Process(x + roomMix * e);
                    if (micEq) y = micLp[c].Process(micShelf[c].Process(y));
                    float o = (float)highCut[c].Process(lowCut[c].Process(y));
                    if (c == 0) l[i] = o; else r[i] = o;
                }
            }
        }
        if (acoustic)
        {
            var side = amp.AcousticSide(n);
            for (int i = 0; i < side.Length; i++) { l[i] += side[i]; r[i] -= side[i]; }
        }
        return inPk;
    }

    static IEnumerable<(T A, T B)> Zip<T>(T[] a, T[] b)
    {
        for (int i = 0; i < a.Length && i < b.Length; i++) yield return (a[i], b[i]);
    }
}
