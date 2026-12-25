using System;
using System.Collections.Generic;
using System.Globalization;

namespace Jwala.Dsp;

/// <summary>Cabinet settings: model / user IR plus virtual mic placement.</summary>
public sealed class CabParams
{
    public volatile bool Enabled = true;
    public volatile int Model;           // 0..2 built-in, 3 = user IR
    public readonly Param MicPos = new("MIC POS", 0.3f, v => v < 0.15f ? "CAP" : v < 0.6f ? "CAP EDGE" : "CONE");
    public readonly Param Distance = new("DISTANCE", 0.15f, v => (1 + v * 30).ToString("0") + " cm");
    public readonly Param LowCut = new("LOW CUT", 0.15f, v => Fmt.Hz(20 * Math.Pow(15, v)));
    public readonly Param HighCut = new("HIGH CUT", 0.8f, v => v > 0.98f ? "OFF" : Fmt.Hz(3000 * Math.Pow(20000 / 3000.0, v)));
    public string IrPath;
    public float[] IrData; public int IrRate;
    public Param[] Knobs => new[] { MicPos, Distance, LowCut, HighCut };
}

/// <summary>Everything the user can set. Survives audio restarts; presets read/write it.</summary>
public sealed class RigModel
{
    public readonly AmpParams Amp = new();
    /// <summary>Process the right input channel separately instead of ignoring it (mono input default).</summary>
    public volatile bool StereoInput;
    public readonly CabParams Cab = new();
    public readonly EqParams Eq = new();
    public readonly Tuner Tuner = new();
    public readonly SampleEffect[] Pre = { new Compressor(), new Overdrive(), new Distortion(), new Fuzz() };
    public readonly StereoEffect[] Post = { new Doubler(), new Chorus(), new Phaser(), new Delay(), new Reverb() };

    public IEnumerable<Effect> AllEffects { get { foreach (var e in Pre) yield return e; foreach (var e in Post) yield return e; } }

    public Dictionary<string, float> Save()
    {
        var d = new Dictionary<string, float>();
        foreach (var p in Amp.Globals) d["global." + p.Name] = p.Value;
        d["global.STEREO"] = StereoInput ? 1 : 0;
        foreach (var p in Amp.HeadKnobs) d["amp." + p.Name] = p.Value;
        d["amp.CHANNEL"] = (int)Amp.Channel; d["amp.BRIGHT"] = Amp.Bright ? 1 : 0;
        d["amp.DECAY"] = Amp.Decay ? 1 : 0; d["amp.ATTACK"] = Amp.Attack ? 1 : 0; d["amp.DYNAMIC"] = Amp.Dynamic ? 1 : 0;
        d["amp.STANDBY"] = Amp.Standby ? 1 : 0;
        foreach (var p in Amp.Oriole) d["oriole." + p.Name] = p.Value;
        d["oriole.HALF"] = Amp.HalfPower ? 1 : 0;
        foreach (var p in Amp.Myna) d["myna." + p.Name] = p.Value;
        d["myna.BRIGHT"] = Amp.MynaBright ? 1 : 0;
        d["myna.CRUNCH"] = Amp.MynaCrunch ? 1 : 0;
        d["myna.OD BRIGHT"] = Amp.MynaOdBright ? 1 : 0;
        foreach (var p in Amp.Nightjar) d["nightjar." + p.Name] = p.Value;
        foreach (var p in Amp.Silverbird) d["silverbird." + p.Name] = p.Value;
        for (int c = 0; c < 3; c++)
        {
            d[$"silverbird.CH{c + 1} MODE"] = Amp.SbMode[c];
            d[$"silverbird.CH{c + 1} 50W"] = Amp.SbHalf[c] ? 1 : 0;
            d[$"silverbird.CH{c + 1} TUBE"] = Amp.SbTube[c] ? 1 : 0;
        }
        d["silverbird.EL34"] = Amp.SbEL34 ? 1 : 0;
        d["silverbird.SPONGY"] = Amp.SbSpongy ? 1 : 0;
        d["silverbird.SOLO ON"] = Amp.SbSolo ? 1 : 0;
        foreach (var p in Amp.Onyx) d["onyx." + p.Name] = p.Value;
        d["onyx.BRIGHT"] = Amp.OnyxBright ? 1 : 0;
        d["onyx.TREBLE SHIFT"] = Amp.OnyxTrebleShift ? 1 : 0;
        d["onyx.BASS SHIFT"] = Amp.OnyxBassShift ? 1 : 0;
        d["onyx.DEEP"] = Amp.OnyxDeep ? 1 : 0;
        d["onyx.LEAD BRIGHT"] = Amp.OnyxLeadBright ? 1 : 0;
        d["onyx.EQ"] = Amp.OnyxEq;
        d["onyx.CLASS A"] = Amp.OnyxClassA ? 1 : 0;
        foreach (var p in Amp.Ibis) d["ibis." + p.Name] = p.Value;
        for (int i = 0; i < IbisKnob.Switches.Length; i++) d["ibis." + IbisKnob.Switches[i]] = Amp.IbisSwitch[i] ? 1 : 0;
        for (int i = 0; i < IbisKnob.Selects.Length; i++) d["ibis." + IbisKnob.Selects[i].Key] = Amp.IbisSelect[i];
        foreach (var p in Amp.Falcon) d["falcon." + p.Name] = p.Value;
        for (int i = 0; i < FalconKnob.Switches.Length; i++) d["falcon." + FalconKnob.Switches[i]] = Amp.FalconSwitch[i] ? 1 : 0;
        d["cab.ON"] = Cab.Enabled ? 1 : 0; d["cab.MODEL"] = Cab.Model;
        foreach (var p in Cab.Knobs) d["cab." + p.Name] = p.Value;
        d["eq.ON"] = Eq.Enabled ? 1 : 0;
        foreach (var p in Eq.Knobs) d["eq." + p.Name] = p.Value;
        foreach (var e in AllEffects)
        {
            d[e.Id + ".ON"] = e.Enabled ? 1 : 0;
            foreach (var p in e.Params) d[e.Id + "." + p.Name] = p.Value;
        }
        return d;
    }

    /// <summary>Applies a state; anything missing falls back to defaults (presets can be partial).</summary>
    public void Load(IDictionary<string, float> d, bool includeGlobals = false)
    {
        // states saved on LEAD II open on the MYNA's OVERDRIVE channel, sounding the same; ones saved on the first
        // ONYX open on the new one
        if (d != null) { d = new Dictionary<string, float>(d); Channels.RetireLeadII(d); Channels.RetireOnyx(d); }
        float Get(string k, float def) => d != null && d.TryGetValue(k, out var v) ? v : def;
        if (includeGlobals) foreach (var p in Amp.Globals) p.Value = Get("global." + p.Name, p.Default);
        if (includeGlobals) StereoInput = Get("global.STEREO", 0) > 0.5f;
        foreach (var p in Amp.HeadKnobs) p.Value = Get("amp." + p.Name, p.Default);
        Amp.Channel = (Channel)(int)Get("amp.CHANNEL", (int)Channel.OnyxLead); Amp.Bright = Get("amp.BRIGHT", 0) > 0.5f;
        Amp.Decay = Get("amp.DECAY", 0) > 0.5f; Amp.Attack = Get("amp.ATTACK", 0) > 0.5f; Amp.Dynamic = Get("amp.DYNAMIC", 0) > 0.5f;
        Amp.Standby = Get("amp.STANDBY", 0) > 0.5f;
        foreach (var p in Amp.Oriole) p.Value = Get("oriole." + p.Name, p.Default);
        Amp.HalfPower = Get("oriole.HALF", 0) > 0.5f;
        foreach (var p in Amp.Myna) p.Value = Get("myna." + p.Name, p.Default);
        Amp.MynaBright = Get("myna.BRIGHT", 0) > 0.5f;
        Amp.MynaCrunch = Get("myna.CRUNCH", 0) > 0.5f;
        Amp.MynaOdBright = Get("myna.OD BRIGHT", 0) > 0.5f;
        foreach (var p in Amp.Nightjar) p.Value = Get("nightjar." + p.Name, p.Default);
        foreach (var p in Amp.Silverbird) p.Value = Get("silverbird." + p.Name, p.Default);
        for (int c = 0; c < 3; c++)
        {
            Amp.SbMode[c] = Math.Clamp((int)Math.Round(Get($"silverbird.CH{c + 1} MODE", SilverbirdKnob.ModeDefault[c])), 0, SilverbirdKnob.Modes[c].Length - 1);
            Amp.SbHalf[c] = Get($"silverbird.CH{c + 1} 50W", 0) > 0.5f;
            Amp.SbTube[c] = Get($"silverbird.CH{c + 1} TUBE", 0) > 0.5f;
        }
        Amp.SbEL34 = Get("silverbird.EL34", 0) > 0.5f;
        Amp.SbSpongy = Get("silverbird.SPONGY", 0) > 0.5f;
        Amp.SbSolo = Get("silverbird.SOLO ON", 0) > 0.5f;
        foreach (var p in Amp.Onyx) p.Value = Get("onyx." + p.Name, p.Default);
        Amp.OnyxBright = Get("onyx.BRIGHT", 0) > 0.5f;
        Amp.OnyxTrebleShift = Get("onyx.TREBLE SHIFT", 0) > 0.5f;
        Amp.OnyxBassShift = Get("onyx.BASS SHIFT", 0) > 0.5f;
        Amp.OnyxDeep = Get("onyx.DEEP", 0) > 0.5f;
        Amp.OnyxLeadBright = Get("onyx.LEAD BRIGHT", 0) > 0.5f;
        Amp.OnyxEq = Math.Clamp((int)Math.Round(Get("onyx.EQ", OnyxKnob.EqAuto)), 0, 2);
        Amp.OnyxClassA = Get("onyx.CLASS A", 0) > 0.5f;
        foreach (var p in Amp.Ibis) p.Value = Get("ibis." + p.Name, p.Default);
        for (int i = 0; i < IbisKnob.Switches.Length; i++) Amp.IbisSwitch[i] = Get("ibis." + IbisKnob.Switches[i], 0) > 0.5f;
        for (int i = 0; i < IbisKnob.Selects.Length; i++) Amp.IbisSelect[i] = Math.Clamp((int)Math.Round(Get("ibis." + IbisKnob.Selects[i].Key, IbisKnob.Selects[i].Default)), 0, 2);
        foreach (var p in Amp.Falcon) p.Value = Get("falcon." + p.Name, p.Default);
        for (int i = 0; i < FalconKnob.Switches.Length; i++) Amp.FalconSwitch[i] = Get("falcon." + FalconKnob.Switches[i], 0) > 0.5f;
        Cab.Enabled = Get("cab.ON", 1) > 0.5f;
        int m = (int)Get("cab.MODEL", 0); Cab.Model = m == 3 && Cab.IrData == null ? 0 : m;
        foreach (var p in Cab.Knobs) p.Value = Get("cab." + p.Name, p.Default);
        Eq.Enabled = Get("eq.ON", 0) > 0.5f;
        foreach (var p in Eq.Knobs) p.Value = Get("eq." + p.Name, p.Default);
        foreach (var e in AllEffects)
        {
            e.Enabled = Get(e.Id + ".ON", 0) > 0.5f;
            foreach (var p in e.Params) p.Value = Get(e.Id + "." + p.Name, p.Default);
        }
    }
}

/// <summary>The running signal chain at one sample rate: gate → stomps → amp → cab → graphic EQ → stereo FX.</summary>
public sealed class Rig
{
    public readonly double SampleRate;
    public readonly RigModel M;
    public float InputPeak, OutputPeakL, OutputPeakR, GateOpen;

    readonly RigChannel left, right;
    int cabModel = -1; float[] cabIr;
    readonly GraphicEq eq;
    OnePole outDcL, outDcR;
    double sOut, smooth;
    float[] dummy = new float[0];

    public Rig(double fs, RigModel m)
    {
        SampleRate = fs; M = m;
        left = new RigChannel(fs, m);
        right = new RigChannel(fs, m);
        eq = new GraphicEq(fs, m.Eq);
        foreach (var e in m.Post) e.Prepare(fs);
        outDcL.SetLowPass(fs, 10); outDcR.SetLowPass(fs, 10);
        smooth = 1 - Math.Exp(-1 / (fs * 0.02));
        UpdateCabIr();
    }

    static double Db(double db) => Math.Pow(10, db / 20);

    /// <summary>Rebuilds the cab IRs. Call from the UI thread when the model or user IR changes.</summary>
    public void UpdateCabIr()
    {
        var c = M.Cab;
        int model = c.Model; float[] data = c.IrData; int rate = c.IrRate;
        left.SwapCab(Cab.Build(SampleRate, model, data, rate));
        right.SwapCab(Cab.Build(SampleRate, model, data, rate));
        cabModel = model; cabIr = data;
    }

    public bool CabStale => cabModel != M.Cab.Model || cabIr != M.Cab.IrData;

    /// <summary>Mono input overload (the right input is ignored unless stereo input is on).</summary>
    public void Process(ReadOnlySpan<float> input, Span<float> l, Span<float> r) => Process(input, input, l, r);

    /// <summary>Stereo-capable input: left and right inputs run separate front ends and cabs when
    /// M.StereoInput is on, then the resulting stereo pair goes through the shared EQ and post effects.</summary>
    public void Process(ReadOnlySpan<float> inputL, ReadOnlySpan<float> inputR, Span<float> l, Span<float> r)
    {
        int n = inputL.Length;
        if (dummy.Length < n) dummy = new float[n];
        M.Tuner.Write(inputL);
        var a = M.Amp;
        double tOut = a.Output.Value < 0.001 || (M.Tuner.Active && M.Tuner.MuteOutput) ? 0 : Db(-40 + 46 * a.Output.Value);

        bool stereo = M.StereoInput && inputR.Length >= n;
        float inPk;
        if (stereo)
        {
            var d = dummy.AsSpan(0, n);
            float pl = left.Process(inputL, l, d, M);
            float pr = right.Process(inputR, d, r, M);
            inPk = Math.Max(pl, pr);
        }
        else
        {
            inPk = left.Process(inputL, l, r, M);
        }

        eq.Process(l, r);
        foreach (var e in M.Post) e.Process(l, r);

        float pkL = 0, pkR = 0;
        for (int i = 0; i < n; i++)
        {
            sOut += smooth * (tOut - sOut);
            double ol = Clip(outDcL.HighPass(l[i]) * sOut), or = Clip(outDcR.HighPass(r[i]) * sOut);
            l[i] = (float)ol; r[i] = (float)or;
            if (Math.Abs(l[i]) > pkL) pkL = Math.Abs(l[i]);
            if (Math.Abs(r[i]) > pkR) pkR = Math.Abs(r[i]);
        }
        InputPeak = Math.Max(inPk, InputPeak * 0.85f);
        OutputPeakL = Math.Max(pkL, OutputPeakL * 0.85f);
        OutputPeakR = Math.Max(pkR, OutputPeakR * 0.85f);
        GateOpen = left.GateGain;
    }

    /// <summary>Transparent below 0.8, smooth limiting above, never exceeds ±1.</summary>
    static double Clip(double x)
    {
        if (!double.IsFinite(x)) return 0;
        double ax = Math.Abs(x);
        if (ax <= 0.8) return x;
        return Math.Sign(x) * (0.8 + 0.2 * Math.Tanh((ax - 0.8) / 0.2));
    }
}


/// <summary>Factory presets (partial states; unspecified values use defaults, effects off).</summary>
public static class FactoryPresets
{
    /// <summary>Factory presets renamed when LEAD II was retired into the MYNA: (old name, new name).</summary>
    static readonly (string Old, string New)[] Renamed = { ("Lead II Rhythm", "Myna Rhythm"), ("Lead II Solo", "Myna Solo") };

    /// <summary>A factory preset's current name, for a name saved before it was renamed.</summary>
    public static string CurrentName(string name)
    {
        foreach (var (o, n) in Renamed) if (string.Equals(o, name, StringComparison.OrdinalIgnoreCase)) return n;
        return name;
    }

    public static readonly (string Name, Dictionary<string, float> State)[] All =
    {
        ("Init", S("amp.CHANNEL=17 onyx.VOLUME 1=0.5 onyx.TREBLE=0.6 onyx.BASS=0.4 onyx.MIDDLE=0.5 onyx.MASTER=0.5")),
        ("Glass Clean", S("amp.CHANNEL=17 onyx.VOLUME 1=0.42 onyx.BRIGHT=1 onyx.TREBLE=0.6 onyx.BASS=0.5 onyx.MIDDLE=0.45 onyx.MASTER=0.55 onyx.PRESENCE=0.45 cab.MODEL=1 chorus.MIX=0.35 chorus.ON=1 comp.ON=1 comp.SUSTAIN=0.45 delay.MIX=0.22 delay.ON=1 delay.TIME=0.62 reverb.ON=1 reverb.SHIMMER=0.595")),
        ("Ambient Shimmer", S("amp.CHANNEL=17 onyx.VOLUME 1=0.4 onyx.TREBLE=0.6 onyx.BASS=0.6 onyx.MIDDLE=0.4 onyx.MASTER=0.65 onyx.PRESENCE=0.25 cab.MIC POS=0.731 cab.MODEL=1 comp.ON=1 delay.FEEDBACK=0.55 delay.MIX=0.35 delay.MOD=0.45 delay.SPREAD=1 delay.TIME=0.754 reverb.DECAY=0.51 reverb.MIX=0.55 reverb.ON=1 reverb.PREDELAY=0.3 reverb.SHIMMER=0.563 reverb.SIZE=0.9")),
        ("Classic Crunch", S("amp.CHANNEL=18 onyx.VOLUME 1=0.6 onyx.LEAD DRIVE=0.3 onyx.LEAD MASTER=0.5 onyx.TREBLE=0.6 onyx.BASS=0.35 onyx.MIDDLE=0.65 onyx.MASTER=0.5 onyx.PRESENCE=0.45 doubler.AMOUNT=0.4 doubler.ON=1 reverb.DECAY=0.3 reverb.MIX=0.18 reverb.ON=1")),
        ("Blues Lead", S("amp.CHANNEL=18 onyx.VOLUME 1=0.65 onyx.LEAD DRIVE=0.35 onyx.LEAD MASTER=0.5 onyx.TREBLE=0.5 onyx.BASS=0.4 onyx.MIDDLE=0.7 onyx.MASTER=0.5 onyx.CLASS A=1 cab.MODEL=2 delay.FEEDBACK=0.25 delay.MIX=0.18 delay.ON=1 delay.TIME=0.5 od.DRIVE=0.5 od.LEVEL=0.55 od.ON=1 reverb.MIX=0.22 reverb.ON=1")),
        ("K-800 Crunch", S("amp.BASS=0.5 amp.CHANNEL=5 amp.GAIN=0.55 amp.MASTER=0.55 amp.MIDDLE=0.65 amp.PRESENCE=0.45 amp.TREBLE=0.55 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1")),
        ("K-800 Boosted Lead", S("amp.BASS=0.45 amp.CHANNEL=5 amp.GAIN=0.85 amp.MASTER=0.55 amp.MIDDLE=0.7 amp.PRESENCE=0.4 amp.TREBLE=0.5 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.55 reverb.MIX=0.2 reverb.ON=1")),
        ("Oriole-100 Clean", S("amp.CHANNEL=7 oriole.CLEAN VOLUME=0.55 oriole.CLEAN TREBLE=0.6 oriole.CLEAN BASS=0.55 oriole.ATTENUATOR=0.8 oriole.REVERB=0.35")),
        ("Oriole-100 Crunch", S("amp.CHANNEL=8 oriole.GAIN=0.42 oriole.BASS=0.5 oriole.MIDDLE=0.65 oriole.TREBLE=0.55 oriole.VOLUME=0.55 oriole.ATTENUATOR=0.8 oriole.REVERB=0.2")),
        ("Oriole-100 Doom", S("amp.CHANNEL=8 oriole.GAIN=0.9 oriole.BASS=0.7 oriole.MIDDLE=0.7 oriole.TREBLE=0.45 oriole.VOLUME=0.6 oriole.ATTENUATOR=0.85 oriole.REVERB=0.15 oriole.HALF=1 cab.MODEL=0")),
        ("Myna Clean", S("amp.CHANNEL=9 myna.NORMAL GAIN=0.3 myna.NORMAL VOLUME=0.6 myna.BRIGHT=1 myna.BASS=0.5 myna.MIDDLE=0.5 myna.TREBLE=0.6 myna.PRESENCE=0.45 myna.MASTER=0.75 chorus.MIX=0.3 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1")),
        ("Myna Crunch", S("amp.CHANNEL=9 myna.NORMAL GAIN=0.55 myna.NORMAL VOLUME=0.5 myna.CRUNCH=1 myna.BASS=0.55 myna.MIDDLE=0.6 myna.TREBLE=0.55 myna.PRESENCE=0.5 myna.MASTER=0.75 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1")),
        ("Myna Rhythm", S("amp.CHANNEL=10 cab.MIC POS=0.25 doubler.ON=1 myna.BASS=0.55 myna.DEPTH=0.6 myna.MASTER=0.75 myna.MIDDLE=0.45 myna.OVERDRIVE GAIN=0.5 myna.OVERDRIVE VOLUME=0.5 myna.PRESENCE=0.55 myna.TREBLE=0.6 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.6")),
        ("Myna Lead", S("amp.CHANNEL=10 myna.OVERDRIVE GAIN=0.7 myna.OVERDRIVE VOLUME=0.5 myna.BASS=0.5 myna.MIDDLE=0.65 myna.TREBLE=0.55 myna.PRESENCE=0.5 myna.DEPTH=0.5 myna.MASTER=0.75 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1")),
        ("Myna Solo", S("amp.CHANNEL=10 delay.DUCK=0.6 delay.FEEDBACK=0.42 delay.ON=1 delay.SPREAD=0.8 delay.TIME=0.66 myna.BASS=0.5 myna.DEPTH=0.4 myna.MASTER=0.75 myna.MIDDLE=0.65 myna.OVERDRIVE GAIN=0.65 myna.OVERDRIVE VOLUME=0.5 myna.PRESENCE=0.5 myna.TREBLE=0.6 od.DRIVE=0.2 od.LEVEL=0.75 od.ON=1 reverb.DECAY=0.55 reverb.MIX=0.28 reverb.ON=1")),
        ("Nightjar Clean", S("amp.CHANNEL=11 nightjar.CH1 GAIN=0.3 nightjar.CH1 LOW=0.5 nightjar.CH1 MID=0.5 nightjar.CH1 HIGH=0.6 nightjar.CH1 VOLUME=0.55 nightjar.CH1 PRESENCE=0.45 chorus.MIX=0.3 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1")),
        ("Nightjar Crunch", S("amp.CHANNEL=12 nightjar.CH2 GAIN=0.45 nightjar.CH2 LOW=0.55 nightjar.CH2 MID=0.6 nightjar.CH2 HIGH=0.55 nightjar.CH2 VOLUME=0.5 nightjar.CH2 PRESENCE=0.5 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1")),
        ("Nightjar Rhythm", S("amp.CHANNEL=13 nightjar.CH3 GAIN=0.5 nightjar.CH3 LOW=0.55 nightjar.CH3 MID=0.4 nightjar.CH3 HIGH=0.6 nightjar.CH3 VOLUME=0.5 nightjar.CH3 PRESENCE=0.55 doubler.ON=1 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.6")),
        ("Nightjar Lead", S("amp.CHANNEL=13 nightjar.CH3 GAIN=0.7 nightjar.CH3 LOW=0.5 nightjar.CH3 MID=0.65 nightjar.CH3 HIGH=0.55 nightjar.CH3 VOLUME=0.5 nightjar.CH3 PRESENCE=0.5 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1")),
        ("Falcon Clean", S("amp.CHANNEL=23 falcon.GAIN 1=0.45 falcon.BRIGHT 1=1 falcon.TREBLE 1=0.45 falcon.MIDDLE 1=0.55 falcon.BASS 1=0.45 falcon.VOLUME 1=0.65 falcon.DEEP=0.2 chorus.MIX=0.25 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1")),
        ("Falcon Crunch", S("amp.CHANNEL=24 falcon.GAIN 2=0.45 falcon.TREBLE 2=0.55 falcon.MIDDLE 2=0.55 falcon.BASS 2=0.45 falcon.VOLUME 2=0.5 falcon.DEEP=0.25 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1")),
        ("Falcon Heavy Rhythm", S("amp.CHANNEL=25 falcon.GAIN 3=0.5 falcon.TREBLE 3=0.5 falcon.MIDDLE 3=0.55 falcon.BASS 3=0.5 falcon.VOLUME 3=0.5 falcon.PRESENCE=0.55 falcon.DEEP=0.45 doubler.ON=1")),
        ("Falcon Lead", S("amp.CHANNEL=26 falcon.GAIN 4=0.55 falcon.TREBLE 4=0.5 falcon.MIDDLE 4=0.6 falcon.BASS 4=0.5 falcon.VOLUME 4=0.5 falcon.SEND 2=1 falcon.MIX=0.3 falcon.PRESENCE=0.45 falcon.DEEP=0.3 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1")),
        ("Silverbird Clean", S("amp.CHANNEL=14 silverbird.CH1 GAIN=0.45 silverbird.CH1 TREBLE=0.5 silverbird.CH1 MID=0.4 silverbird.CH1 BASS=0.45 silverbird.CH1 PRESENCE=0.6 silverbird.CH1 MASTER=0.6 silverbird.CH1 MODE=0 chorus.MIX=0.3 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1")),
        ("Silverbird Pushed", S("amp.CHANNEL=14 silverbird.CH1 GAIN=0.55 silverbird.CH1 TREBLE=0.5 silverbird.CH1 MID=0.55 silverbird.CH1 BASS=0.35 silverbird.CH1 PRESENCE=0.45 silverbird.CH1 MASTER=0.5 silverbird.CH1 MODE=1 silverbird.CH1 50W=1 silverbird.CH1 TUBE=1 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1")),
        ("Silverbird Liquid Lead", S("amp.CHANNEL=15 silverbird.CH2 GAIN=0.6 silverbird.CH2 TREBLE=0.5 silverbird.CH2 MID=0.55 silverbird.CH2 BASS=0.45 silverbird.CH2 PRESENCE=0.35 silverbird.CH2 MASTER=0.5 silverbird.CH2 MODE=1 silverbird.CH2 TUBE=1 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1")),
        ("Silverbird Modern Rhythm", S("amp.CHANNEL=16 silverbird.CH3 GAIN=0.48 silverbird.CH3 TREBLE=0.55 silverbird.CH3 MID=0.35 silverbird.CH3 BASS=0.45 silverbird.CH3 PRESENCE=0.45 silverbird.CH3 MASTER=0.45 silverbird.CH3 MODE=2 doubler.ON=1 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.6")),
        ("Onyx Clean", S("amp.CHANNEL=17 onyx.VOLUME 1=0.45 onyx.BRIGHT=1 onyx.TREBLE=0.55 onyx.BASS=0.45 onyx.MIDDLE=0.45 onyx.MASTER=0.6 onyx.PRESENCE=0.4 onyx.REVERB=0.35 chorus.MIX=0.25 chorus.ON=1")),
        ("Onyx Crunch Rhythm", S("amp.CHANNEL=18 onyx.VOLUME 1=0.75 onyx.TREBLE=0.7 onyx.BASS=0.2 onyx.MIDDLE=0.25 onyx.MASTER=0.45 onyx.LEAD DRIVE=0.6 onyx.LEAD MASTER=0.5 onyx.PRESENCE=0.4 onyx.TREBLE SHIFT=1 onyx.DEEP=1 onyx.EQ=0 onyx.EQ 80=0.72 onyx.EQ 240=0.55 onyx.EQ 750=0.25 onyx.EQ 2200=0.62 onyx.EQ 6600=0.66 doubler.ON=1")),
        ("Onyx Liquid Lead", S("amp.CHANNEL=18 onyx.VOLUME 1=0.75 onyx.TREBLE=0.6 onyx.BASS=0.3 onyx.MIDDLE=0.6 onyx.MASTER=0.5 onyx.LEAD DRIVE=0.75 onyx.LEAD MASTER=0.5 onyx.PRESENCE=0.35 onyx.REVERB=0.2 onyx.EQ=0 onyx.EQ 80=0.55 onyx.EQ 240=0.55 onyx.EQ 750=0.5 onyx.EQ 2200=0.58 onyx.EQ 6600=0.5 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1")),
        ("Ibis Clean", S("amp.CHANNEL=19 ibis.GAIN 1=0.35 ibis.BASS 1-2=0.5 ibis.MIDDLE 1-2=0.5 ibis.TREBLE 1-2=0.55 ibis.VOLUME 1=0.6 ibis.SCOOP 1=1 chorus.MIX=0.25 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1")),
        ("Ibis Crunch", S("amp.CHANNEL=20 ibis.GAIN 2=0.5 ibis.BASS 1-2=0.55 ibis.MIDDLE 1-2=0.6 ibis.TREBLE 1-2=0.55 ibis.VOLUME 2=0.5 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1")),
        ("Ibis Modern Rhythm", S("amp.CHANNEL=21 ibis.GAIN 3=0.5 ibis.BASS 3-4=0.55 ibis.MIDDLE 3-4=0.5 ibis.TREBLE 3-4=0.55 ibis.VOLUME 3=0.5 ibis.PRESENCE=0.55 ibis.MODERN 3=1 ibis.DEPTH=1 doubler.ON=1")),
        ("Ibis Singing Lead", S("amp.CHANNEL=22 ibis.GAIN 4=0.6 ibis.BASS 3-4=0.5 ibis.MIDDLE 3-4=0.65 ibis.TREBLE 3-4=0.5 ibis.VOLUME 4=0.5 ibis.PRESENCE=0.45 ibis.SHIFT=1 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1")),
        ("Aggro Lush", S("amp.CHANNEL=10 cab.DISTANCE=0.12 cab.HIGH CUT=1 cab.LOW CUT=0 cab.MIC POS=0.24 delay.ON=1 eq.125=0.433 eq.16K=0.512 eq.1K=0.568 eq.250=0.458 eq.2K=0.596 eq.4K=0.604 eq.500=0.489 eq.63=0.447 eq.8K=0.578 eq.ON=1 myna.BASS=0.432 myna.DEPTH=0.853 myna.MASTER=0.75 myna.MIDDLE=0.532 myna.OD BRIGHT=1 myna.OVERDRIVE GAIN=0.275 myna.OVERDRIVE VOLUME=0.873 myna.PRESENCE=1 myna.TREBLE=1 reverb.DECAY=0.62 reverb.MIX=0.663 reverb.ON=1 reverb.PREDELAY=0.34 reverb.SHIMMER=1 reverb.TONE=0.7")),
        ("Fuzz Wall", S("amp.CHANNEL=17 onyx.VOLUME 1=0.6 onyx.TREBLE=0.55 onyx.BASS=0.45 onyx.MIDDLE=0.6 onyx.MASTER=0.5 fuzz.ON=1 fuzz.SUSTAIN=0.75 fuzz.TONE=0.45 phaser.MIX=0.4 phaser.ON=1 reverb.MIX=0.25 reverb.ON=1")),
        ("Rodent Grunge", S("amp.CHANNEL=17 onyx.VOLUME 1=0.65 onyx.TREBLE=0.55 onyx.BASS=0.45 onyx.MIDDLE=0.6 onyx.MASTER=0.5 onyx.DEEP=1 chorus.MIX=0.4 chorus.ON=1 chorus.RATE=0.25 dist.DIST=0.65 dist.FILTER=0.4 dist.ON=1 doubler.ON=1")),
        ("Acoustic 1", S("amp.BASS=0 amp.CHANNEL=3 amp.DEPTH=0 amp.GAIN=0.56 amp.MIDDLE=0 amp.PRESENCE=0.45 amp.TREBLE=0.73 cab.ON=0 comp.ATTACK=0.6 comp.LEVEL=0.35 comp.ON=1 comp.SUSTAIN=0.25 reverb.DECAY=0.2 reverb.MIX=0.32 reverb.MOD=0.2 reverb.ON=1 reverb.PREDELAY=0.05 reverb.SIZE=0.5")),
        ("Acoustic 2", S("amp.BASS=0.2 amp.CHANNEL=3 amp.DEPTH=0 amp.GAIN=0.85 amp.MIDDLE=0.87 amp.PRESENCE=0.36 amp.TREBLE=1 cab.ON=0 comp.ATTACK=0.6 comp.LEVEL=0.35 comp.ON=1 comp.SUSTAIN=0.25 reverb.DECAY=0.35 reverb.MIX=0.35 reverb.MOD=0.2 reverb.ON=1 reverb.PREDELAY=0.05 reverb.SIZE=0.5")),
        ("Acoustic 3", S("amp.ATTACK=1 amp.CHANNEL=3 amp.DECAY=1 amp.DEPTH=0.5 amp.DYNAMIC=1 amp.GAIN=0.5 amp.MIDDLE=0.5 amp.PRESENCE=0.4 amp.TREBLE=0.5 cab.ON=0 comp.ATTACK=0.6 comp.LEVEL=0.35 comp.ON=1 comp.SUSTAIN=0.25 reverb.DECAY=0.35 reverb.MIX=0.15 reverb.MOD=0.2 reverb.ON=1 reverb.PREDELAY=0.05 reverb.SIZE=0.5")),
        ("Acoustic Lake", S("amp.BASS=0.625 amp.BRIGHT=1 amp.CHANNEL=3 amp.DEPTH=0.8 amp.GAIN=0.763 amp.MASTER=0.458 amp.MIDDLE=0.537 amp.PRESENCE=0.678 amp.TREBLE=0.657 cab.DISTANCE=0.12 cab.HIGH CUT=1 cab.LOW CUT=0 cab.MIC POS=0.24 delay.ON=1 eq.125=0.836 eq.16K=0.794 eq.1K=0.164 eq.250=0.794 eq.2K=0.193 eq.4K=0.296 eq.500=0.675 eq.63=0.754 eq.8K=0.689 reverb.DECAY=0.62 reverb.MIX=0.663 reverb.ON=1 reverb.PREDELAY=0.34 reverb.SHIMMER=1 reverb.TONE=0.7")),
    };

    static Dictionary<string, float> S(string spec)
    {
        var d = new Dictionary<string, float>();
        // keys may contain spaces ("cab.MIC POS"), so split on '=' boundaries
        var parts = spec.Split('=');
        string key = parts[0];
        for (int i = 1; i < parts.Length; i++)
        {
            string seg = parts[i];
            int sp = i < parts.Length - 1 ? seg.IndexOf(' ') : -1;
            string val = sp < 0 ? seg : seg[..sp];
            d[key.Trim()] = float.Parse(val, CultureInfo.InvariantCulture);
            if (sp >= 0) key = seg[(sp + 1)..];
        }
        return d;
    }
}
