using System;
using System.Collections.Generic;

namespace Jwala.Dsp;

/// <summary>LEAD II (4) is retired into the MYNA, whose OVERDRIVE channel is the same circuit: a state on it loads as
/// MynaOverdrive (Channels.RetireLeadII); its number stays taken so saved presets keep theirs. K800High and K800Low are
/// the KESTREL K-800 head's HIGH and LOW input jacks, a second amp on the amp page; OrioleClean and OrioleDirty
/// the ORIOLE head's two channels, a third; MynaNormal and MynaOverdrive the MYNA head's; NightjarClean, NightjarCrunch
/// and NightjarLead the NIGHTJAR head's; SilverbirdCh1 to 3 the SILVERBIRD head's.</summary>
public enum Channel { Clean = 0, Crunch = 1, Lead = 2, Acoustic = 3, LeadII = 4, K800High = 5, K800Low = 6, OrioleClean = 7, OrioleDirty = 8, MynaNormal = 9, MynaOverdrive = 10, NightjarClean = 11, NightjarCrunch = 12, NightjarLead = 13, SilverbirdCh1 = 14, SilverbirdCh2 = 15, SilverbirdCh3 = 16 }

public static class Channels
{
    /// <summary>Display names, by channel number.</summary>
    public static readonly string[] Names = { "CLEAN", "CRUNCH", "LEAD", "ACOUSTIC", "LEAD II (OLD)", "K-800 HIGH", "K-800 LOW", "ORIOLE-100 CLEAN", "ORIOLE-100 DIRTY", "MYNA NORMAL", "MYNA OVERDRIVE", "NIGHTJAR CLEAN", "NIGHTJAR CRUNCH", "NIGHTJAR LEAD", "SILVERBIRD CH1", "SILVERBIRD CH2", "SILVERBIRD CH3" };
    public static bool IsK800(Channel c) => c is Channel.K800High or Channel.K800Low;
    public static bool IsOriole(Channel c) => c is Channel.OrioleClean or Channel.OrioleDirty;
    public static bool IsMyna(Channel c) => c is Channel.MynaNormal or Channel.MynaOverdrive;
    public static bool IsNightjar(Channel c) => c is >= Channel.NightjarClean and <= Channel.NightjarLead;
    public static bool IsSilverbird(Channel c) => c >= Channel.SilverbirdCh1;
    public static string Name(Channel c) => Names[Math.Clamp((int)c, 0, Names.Length - 1)];

    /// <summary>A state on the retired LEAD II becomes MYNA OVERDRIVE with the ONYX knobs it used: GAIN, BASS, MIDDLE,
    /// TREBLE, PRESENCE and DEPTH carry straight over; LEAD II's MASTER becomes OVERDRIVE VOLUME (the same taper, with
    /// the MYNA's MASTER at 7.5, where it is 0 dB); BRIGHT becomes OVERDRIVE BRIGHT. The sound is unchanged. A port of
    /// rust/src/spec.rs retire_lead_ii.</summary>
    public static void RetireLeadII(IDictionary<string, float> st)
    {
        if (st == null || !st.TryGetValue("amp.CHANNEL", out var ch) || (int)Math.Round(ch) != (int)Channel.LeadII) return;
        var amp = new AmpParams();
        float Amp(Param p) => st.TryGetValue("amp." + p.Name, out var v) ? v : p.Default;
        var moves = new (Param From, int To)[]
        {
            (amp.Gain, MynaKnob.OverdriveGain), (amp.Bass, MynaKnob.Bass), (amp.Middle, MynaKnob.Middle), (amp.Treble, MynaKnob.Treble),
            (amp.Presence, MynaKnob.Presence), (amp.Depth, MynaKnob.Depth), (amp.Master, MynaKnob.OverdriveVolume),
        };
        foreach (var (from, to) in moves) st["myna." + amp.Myna[to].Name] = Amp(from);
        st["myna." + amp.Myna[MynaKnob.Master].Name] = 0.75f;
        st["myna.OD BRIGHT"] = st.TryGetValue("amp.BRIGHT", out var b) ? b : 0;
        st["amp.CHANNEL"] = (int)Channel.MynaOverdrive;
    }
}

/// <summary>Amp head knobs plus the global input/gate/output controls.</summary>
/// <summary>Indices into AmpParams.Oriole.</summary>
public static class OrioleKnob
{
    public const int CleanVolume = 0, CleanTreble = 1, CleanBass = 2, Gain = 3, Bass = 4, Middle = 5, Treble = 6, Volume = 7, Attenuator = 8, Reverb = 9;
}

/// <summary>Indices into AmpParams.Myna.</summary>
public static class MynaKnob
{
    public const int NormalGain = 0, NormalVolume = 1, OverdriveGain = 2, OverdriveVolume = 3, Bass = 4, Middle = 5, Treble = 6,
        Presence = 7, Depth = 8, Master = 9;
}

/// <summary>Indices into AmpParams.Nightjar: six knobs per channel.</summary>
public static class NightjarKnob
{
    public const int Gain = 0, Low = 1, Mid = 2, High = 3, Volume = 4, Presence = 5, Per = 6;
    public static int Idx(int ch, int k) => ch * Per + k;
}

/// <summary>Indices into AmpParams.Silverbird: six knobs per channel, then OUTPUT and SOLO.</summary>
public static class SilverbirdKnob
{
    public const int Gain = 0, Treble = 1, Mid = 2, Bass = 3, Presence = 4, Master = 5, Per = 6, Output = 18, Solo = 19;
    public static int Idx(int ch, int k) => ch * Per + k;
    /// <summary>Each channel's modes, top to bottom of its toggle, and the one it starts on.</summary>
    public static readonly string[][] Modes = { new[] { "CLEAN", "PUSHED" }, new[] { "RAW", "VINTAGE", "MODERN" }, new[] { "RAW", "VINTAGE", "MODERN" } };
    public static readonly int[] ModeDefault = { 0, 1, 2 };
}

public sealed class AmpParams
{
    public readonly Param Input = new("INPUT", 0.5f, v => ((-12 + 24 * v) >= 0 ? "+" : "") + (-12 + 24 * v).ToString("0.0") + " dB");
    public readonly Param Gate = new("GATE", 0.25f, v => v < 0.01f ? "OFF" : (-80 + 50 * v).ToString("0") + " dB");
    public readonly Param Output = new("OUTPUT", 0.6f, v => (-40 + 46 * v).ToString("0.0") + " dB");
    public readonly Param Gain = new("GAIN", 0.6f), Bass = new("BASS", 0.5f), Middle = new("MIDDLE", 0.6f), Treble = new("TREBLE", 0.6f),
        Presence = new("PRESENCE", 0.5f), Depth = new("DEPTH", 0.4f), Master = new("MASTER", 0.5f);
    public volatile Channel Channel = Channel.Crunch;
    public volatile bool Bright;
    /// <summary>Acoustic-channel switches (see Dsp/Acoustic.cs).</summary>
    public volatile bool Decay, Attack, Dynamic;
    /// <summary>The K-800's (and the ORIOLE's) STANDBY switch: the head is muted while it is on.</summary>
    public volatile bool Standby;
    /// <summary>The ORIOLE's own knobs, in OrioleKnob order: each channel has its own set, and ATTENUATOR and
    /// REVERB act on both.</summary>
    public readonly Param[] Oriole =
    {
        new("CLEAN VOLUME", 0.5f), new("CLEAN TREBLE", 0.6f), new("CLEAN BASS", 0.5f),
        new("GAIN", 0.5f), new("BASS", 0.5f), new("MIDDLE", 0.6f), new("TREBLE", 0.55f), new("VOLUME", 0.5f),
        new("ATTENUATOR", 0.75f), new("REVERB", 0.25f),
    };
    /// <summary>The ORIOLE's FULL / HALF power switch.</summary>
    public volatile bool HalfPower;
    /// <summary>The MYNA's own knobs, in MynaKnob order (preset keys "myna.NAME"): each channel's GAIN and VOLUME,
    /// the shared tone stack, PRESENCE and DEPTH, and a MASTER for both channels.</summary>
    public readonly Param[] Myna =
    {
        new("NORMAL GAIN", 0.35f), new("NORMAL VOLUME", 0.55f), new("OVERDRIVE GAIN", 0.6f), new("OVERDRIVE VOLUME", 0.5f),
        new("BASS", 0.5f), new("MIDDLE", 0.55f), new("TREBLE", 0.6f), new("PRESENCE", 0.5f), new("DEPTH", 0.4f), new("MASTER", 0.75f),
    };
    /// <summary>The MYNA's NORMAL channel's BRIGHT and CRUNCH switches, and its OVERDRIVE channel's BRIGHT (the panel's
    /// one BRIGHT toggle acts on the selected channel).</summary>
    public volatile bool MynaBright, MynaCrunch, MynaOdBright;
    /// <summary>The NIGHTJAR's own knobs, in NightjarKnob order (preset keys "nightjar.NAME"): each channel's GAIN, LOW,
    /// MID, HIGH, VOLUME and PRESENCE. A port of rust/src/spec.rs NIGHTJAR_KNOBS.</summary>
    public readonly Param[] Nightjar =
    {
        new("CH1 GAIN", 0.4f), new("CH1 LOW", 0.5f), new("CH1 MID", 0.5f), new("CH1 HIGH", 0.6f), new("CH1 VOLUME", 0.5f), new("CH1 PRESENCE", 0.5f),
        new("CH2 GAIN", 0.55f), new("CH2 LOW", 0.55f), new("CH2 MID", 0.5f), new("CH2 HIGH", 0.55f), new("CH2 VOLUME", 0.5f), new("CH2 PRESENCE", 0.5f),
        new("CH3 GAIN", 0.6f), new("CH3 LOW", 0.5f), new("CH3 MID", 0.5f), new("CH3 HIGH", 0.55f), new("CH3 VOLUME", 0.5f), new("CH3 PRESENCE", 0.5f),
    };

    /// <summary>The SILVERBIRD's own knobs, in SilverbirdKnob order (preset keys "silverbird.NAME"). A port of rust/src/spec.rs
    /// SILVERBIRD_KNOBS.</summary>
    public readonly Param[] Silverbird =
    {
        new("CH1 GAIN", 0.45f), new("CH1 TREBLE", 0.55f), new("CH1 MID", 0.4f), new("CH1 BASS", 0.5f), new("CH1 PRESENCE", 0.55f), new("CH1 MASTER", 0.55f),
        new("CH2 GAIN", 0.5f), new("CH2 TREBLE", 0.5f), new("CH2 MID", 0.5f), new("CH2 BASS", 0.5f), new("CH2 PRESENCE", 0.45f), new("CH2 MASTER", 0.5f),
        new("CH3 GAIN", 0.5f), new("CH3 TREBLE", 0.55f), new("CH3 MID", 0.4f), new("CH3 BASS", 0.5f), new("CH3 PRESENCE", 0.5f), new("CH3 MASTER", 0.45f),
        new("OUTPUT", 0.5f), new("SOLO", 0.35f),
    };
    /// <summary>The SILVERBIRD's switches: per channel its mode, 50 WATT and valve rectifier; then EL34s, SPONGY mains and SOLO.</summary>
    public readonly int[] SbMode = (int[])SilverbirdKnob.ModeDefault.Clone();
    public readonly bool[] SbHalf = new bool[3], SbTube = new bool[3];
    public volatile bool SbEL34, SbSpongy, SbSolo;

    public Param[] HeadKnobs => new[] { Gain, Bass, Middle, Treble, Presence, Depth, Master };
    public Param[] Globals => new[] { Input, Gate, Output };
}

/// <summary>
/// One triode gain stage: coupling-cap high-pass, Miller-cap band-limiting, asymmetric
/// grid-conduction clipping with dynamic bias shift (the "blocking" that makes hard
/// picking bloom), plate low-pass, phase inversion.
/// </summary>
sealed class TriodeStage
{
    public double Drive = 1, BiasShift = 0.5;
    OnePole couple, miller, plate, dc;
    double env, atk, rel;
    const double Bias0 = 0.18; // static operating point offset -> even harmonics
    static readonly double Shape0 = Shape(Bias0);

    public void Configure(double fs, double hpHz, double lpHz)
    {
        couple.SetLowPass(fs, hpHz);
        miller.SetLowPass(fs, lpHz);
        plate.SetLowPass(fs, 18000);
        dc.SetLowPass(fs, 8);
        atk = 1 - Math.Exp(-1 / (fs * 0.004));
        rel = 1 - Math.Exp(-1 / (fs * 0.12));
    }

    // Soft, compressive grid-conduction side; harder cutoff side with more headroom.
    static double Shape(double v) => v >= 0 ? v / (1 + v) : -1.6 * Math.Tanh(-v / 1.6);

    public double Process(double x)
    {
        double v = miller.LowPass(couple.HighPass(x)) * Drive;
        double pos = v > 0 ? v : 0;
        env += (pos > env ? atk : rel) * (pos - env);
        double y = Shape(v + Bias0 - env * BiasShift) - Shape0;
        y = plate.LowPass(y);
        y = dc.HighPass(y);
        return -y;
    }
}

/// <summary>
/// Preamp + tone stack + power amp, all at 4x oversampling. Oversampled-slot pedals
/// (drives/fuzz) run inside the same oversampled region so they don't alias either.
/// Channel.Acoustic swaps the tube stages for the acoustic-guitar simulator. Channel.LeadII is retired: it plays as
/// MynaOverdrive, the same circuit (Channels.RetireLeadII). Channel.K800High / K800Low are the KESTREL
/// K-800 head: its own circuit-level preamp (K800), the JCM800 tone stack and the EL34 power amp, also at 8x.
/// Channel.OrioleClean / OrioleDirty are the ORIOLE head: its two-channel preamp (Oriole), a spring tank at
/// the base rate and four EL34s at full or half power, at 8x. Channel.MynaNormal / MynaOverdrive are the MYNA head:
/// LEAD II's preamp with a NORMAL channel built round it (Myna), LEAD II's tone stack and power amp, at 8x.
/// Channel.NightjarClean / NightjarCrunch / NightjarLead are the NIGHTJAR head: three complete channels round LEAD II's
/// input stage (Nightjar), each with its own tone stack, VOLUME and PRESENCE, into LEAD II's power amp, at 8x.
/// </summary>
public sealed class AmpEngine
{
    public readonly double SampleRate;
    readonly AmpParams P;
    readonly SampleEffect[] osPedals;

    readonly double fsOs;
    readonly Oversampler os = new();
    readonly double[] osBuf = new double[Oversampler.Factor];
    readonly TriodeStage[] stages = { new(), new(), new(), new() };
    int stageCount;
    double blend; // Lead only: how much of the first stage's output is blended past the later stages
    readonly ToneStack tone;
    Biquad brightCap, lows, presence, resonance, powerHp;
    double sagEnv, sagAtk, sagRel, sGain, sMaster, smooth;
    double lastPres = -1, lastRes = -1;
    Channel lastCh = (Channel)(-1);
    bool lastBright;
    readonly AcousticSim acoustic;
    /// <summary>The 2x stage that takes the 8x heads from the 4x region up to 8x and back.</summary>
    readonly HalfBandDoubler x2 = new();
    /// <summary>Level out of the MYNA's (LEAD II's) tone stack into its power amp.</summary>
    const double HgToneMakeup = 3.2;
    /// <summary>The KESTREL K-800: preamp, tone stack, power amp input high-pass and power amp, at 8x.</summary>
    readonly K800 k800;
    readonly ToneStack kTone;
    Biquad kHp;
    readonly PowerAmp kPa;
    /// <summary>The K-800's output, ramped down while STANDBY is on.</summary>
    double kOperate = 1;
    /// <summary>Level out of the K-800's tone stack into its power amp.</summary>
    const double K800ToneMakeup = 4.0;
    /// <summary>The ORIOLE: preamp, power amp input high-pass and its power amp at full and half power, at 8x;
    /// the spring tank at the base rate.</summary>
    readonly Oriole oriole;
    Biquad oHp;
    readonly PowerAmp oPa, oPaHalf;
    bool oHalf;
    readonly SpringTank tank;
    /// <summary>The tank's input summed over one base-rate sample's 8x samples, its last two returns
    /// (interpolated across the 8x samples) and the position inside the current one.</summary>
    double tankAcc, tankPrev, tankCur;
    int tankSub;
    /// <summary>Smoothed: the selected channel's VOLUME, the ATTENUATOR and the REVERB level.</summary>
    double sVol, sAtt, sRev;
    /// <summary>Level out of the ORIOLE's dirty tone stack, and its clean channel, into the power amp.</summary>
    const double OrioleDirtyMakeup = 4.0, OrioleCleanMakeup = 7.0;
    /// <summary>The fixed presence its power amp's feedback network leaves (it has no PRESENCE knob).</summary>
    const double OriolePresence = 0.35;
    /// <summary>Spring return level at REVERB 10, against the dry signal.</summary>
    const double OrioleReverb = 1.6;
    /// <summary>The MYNA: preamp (LEAD II's, with its NORMAL channel), tone stack, power amp input high-pass and
    /// power amp, at 8x.</summary>
    readonly Myna myna;
    readonly ToneStack mTone;
    Biquad mHp;
    readonly PowerAmp mPa;
    /// <summary>The K-800 has no DEPTH control: its EL34 power amp's light feedback already lets the 4x12's
    /// low resonance through.</summary>
    const double K800Depth = 0.0;
    /// <summary>The NIGHTJAR: preamp, a tone stack per channel, power amp input high-pass and power amp, at 8x.</summary>
    readonly Nightjar nightjar;
    readonly ToneStack[] nTone;
    Biquad nHp;
    readonly PowerAmp nPa;
    /// <summary>The SILVERBIRD: preamp (with its tone stacks), power amp input high-pass, its power amp with 6L6s and with EL34s.</summary>
    readonly Silverbird silverbird;
    Biquad sHp;
    readonly PowerAmp[] sPa;
    int sEL34;
    (int, Silverbird.Power)? sPower;
    /// <summary>The SILVERBIRD's SOLO at 10: how far above OUTPUT it can go.</summary>
    const double SilverbirdSoloDb = 12;
    /// <summary>The NIGHTJAR has no RESONANCE: the fixed depth its power amp's feedback network leaves.</summary>
    const double NightjarDepth = 0.4;

    public AmpEngine(double sampleRate, AmpParams p, SampleEffect[] osPedals)
    {
        SampleRate = sampleRate; P = p; this.osPedals = osPedals;
        fsOs = sampleRate * Oversampler.Factor;
        foreach (var e in osPedals) e.Prepare(fsOs);
        tone = new ToneStack(fsOs);
        powerHp.HighPass(fsOs, 35, 0.7);
        sagAtk = 1 - Math.Exp(-1 / (fsOs * 0.012));
        sagRel = 1 - Math.Exp(-1 / (fsOs * 0.18));
        smooth = 1 - Math.Exp(-1 / (sampleRate * 0.02));
        acoustic = new AcousticSim(sampleRate);
        k800 = new K800(fsOs * 2);
        kTone = new ToneStack(fsOs * 2, ToneStack.JCM800);
        kHp.HighPass(fsOs * 2, 35, 0.7);
        kPa = new PowerAmp(fsOs * 2, Voicing.EL34);
        oriole = new Oriole(fsOs * 2);
        oHp.HighPass(fsOs * 2, 35, 0.7);
        oPa = new PowerAmp(fsOs * 2, Voicing.EL34);
        oPaHalf = new PowerAmp(fsOs * 2, Voicing.EL34Half);
        tank = new SpringTank(sampleRate);
        myna = new Myna(fsOs * 2);
        mTone = new ToneStack(fsOs * 2, ToneStack.SLO);
        mHp.HighPass(fsOs * 2, 35, 0.7);
        mPa = new PowerAmp(fsOs * 2);
        nightjar = new Nightjar(fsOs * 2);
        nTone = new[] { new ToneStack(fsOs * 2, ToneStack.JCM800), new ToneStack(fsOs * 2, ToneStack.SLO), new ToneStack(fsOs * 2, ToneStack.SLO) };
        nHp.HighPass(fsOs * 2, 35, 0.7);
        nPa = new PowerAmp(fsOs * 2);
        silverbird = new Silverbird(fsOs * 2);
        sHp.HighPass(fsOs * 2, 24, 0.7);
        sPa = new[] { new PowerAmp(fsOs * 2, Silverbird.Recto6L6), new PowerAmp(fsOs * 2, Silverbird.RectoEL34) };
    }

    static double Db(double db) => Math.Pow(10, db / 20);

    void ConfigureChannel(Channel ch, bool bright)
    {
        // (hp Hz, lp Hz, inter-stage gain, bias shift) per stage.
        // Lead: the bass is cut before the first two stages so low notes don't intermodulate with
        // everything above them (tight, even note to note; a shelf after the stages puts it back),
        // and the Miller corners are low so the stages clip a darker signal: less fizz and hiss,
        // the treble comes from the harmonics instead.
        (double, double, double, double)[] cfg = ch switch
        {
            Channel.Clean => new[] { (25.0, 16000.0, 1.0, 0.25), (40.0, 12000.0, 1.8, 0.3) },
            Channel.Crunch => new[] { (35.0, 14000.0, 1.0, 0.4), (110.0, 10000.0, 5.0, 0.5), (60.0, 8500.0, 2.5, 0.6) },
            _ => new[] { (440.0, 6000.0, 1.0, 0.52), (215.0, 4500.0, 9.0, 0.63), (60.0, 3750.0, 10.0, 0.63), (55.0, 3400.0, 2.5, 0.63) },
        };
        // a little of the first stage, unclipped, keeps the lead defined and alive under the sustain
        blend = ch == Channel.Lead ? Db(4.3) : 0;
        lows.LowShelf(fsOs, 300, ch == Channel.Lead ? 8 : 0);
        stageCount = cfg.Length;
        for (int i = 0; i < cfg.Length; i++)
        {
            stages[i].Configure(fsOs, cfg[i].Item1, cfg[i].Item2);
            stages[i].Drive = cfg[i].Item3;
            stages[i].BiasShift = cfg[i].Item4;
        }
        brightCap.HighShelf(fsOs, 2200, (ch == Channel.Clean ? 5 : 3) + (bright ? 5 : 0));
    }

    bool acousticBlock;

    /// <summary>The acoustic channel's stereo side signal for the last block (see AcousticSim.Side); empty when
    /// the last block ran a tube channel.</summary>
    public ReadOnlySpan<float> AcousticSide(int n) => acousticBlock ? acoustic.Side(n) : ReadOnlySpan<float>.Empty;

    /// <summary>Processes a mono block in place.</summary>
    public void Process(Span<float> buf)
    {
        var p = P;
        if (p.Channel == Channel.Acoustic)
        {
            // acoustic: drive pedals still run oversampled, then the body simulator at the base rate
            foreach (var e in osPedals) e.Update();
            Span<double> ab = osBuf;
            for (int n = 0; n < buf.Length; n++)
            {
                os.Up(buf[n], ab);
                for (int k = 0; k < Oversampler.Factor; k++)
                    for (int e = 0; e < osPedals.Length; e++) ab[k] = osPedals[e].Run(ab[k]);
                buf[n] = (float)os.Down(ab);
            }
            acoustic.Process(buf, p);
            acousticBlock = true;
            return;
        }
        acousticBlock = false;
        var chNow = p.Channel;
        // (a state on the retired LEAD II was moved to the MYNA when it was loaded; one left there plays as OVERDRIVE)
        if (chNow == Channel.LeadII) chNow = Channel.MynaOverdrive;
        bool isK = Channels.IsK800(chNow);
        bool isO = Channels.IsOriole(chNow);
        bool isM = Channels.IsMyna(chNow);
        bool isN = Channels.IsNightjar(chNow);
        bool isS = Channels.IsSilverbird(chNow);
        if (isS && chNow > Channel.SilverbirdCh3) chNow = Channel.SilverbirdCh3;
        if (chNow != lastCh || p.Bright != lastBright)
        {
            if (isS)
            {
                // as are the SILVERBIRD's three
                if (!Channels.IsSilverbird(lastCh)) { silverbird.Reset(); sPa[0].Reset(); sPa[1].Reset(); sHp.Reset(); x2.Reset(); }
            }
            else if (isN)
            {
                // the three channels are the head's own relays
                if (!Channels.IsNightjar(lastCh)) { nightjar.Reset(); nPa.Reset(); nHp.Reset(); x2.Reset(); }
            }
            else if (isM)
            {
                // NORMAL <-> OVERDRIVE is the head's own relay
                if (!Channels.IsMyna(lastCh)) { myna.Reset(); mPa.Reset(); mHp.Reset(); x2.Reset(); }
            }
            else if (isO)
            {
                // CLEAN <-> DIRTY is the head's own relay: the amp keeps running
                if (!Channels.IsOriole(lastCh))
                {
                    oriole.Reset(); oPa.Reset(); oPaHalf.Reset(); oHp.Reset(); tank.Reset(); x2.Reset();
                    tankAcc = tankPrev = tankCur = 0; tankSub = 0;
                }
            }
            else if (isK)
            {
                // HIGH <-> LOW is only a different jack: the amp keeps running
                if (!Channels.IsK800(lastCh)) { k800.Reset(); kPa.Reset(); kHp.Reset(); x2.Reset(); }
            }
            else ConfigureChannel(chNow, p.Bright);
            lastCh = chNow; lastBright = p.Bright;
        }
        if (isK)
        {
            k800.Set(p.Gain.Value, chNow == Channel.K800Low, p.Bright, buf.Length, SampleRate);
            kPa.Set(p.Presence.Value, K800Depth);
            kTone.Set(p.Treble.Value, p.Middle.Value, p.Bass.Value);
        }
        bool oDirty = chNow == Channel.OrioleDirty;
        double tVol = 0, tAtt = 0, tRev = 0;
        if (isO)
        {
            var q = p.Oriole;
            oriole.Set(q[OrioleKnob.CleanVolume].Value, q[OrioleKnob.CleanTreble].Value, q[OrioleKnob.CleanBass].Value,
                q[OrioleKnob.Gain].Value, q[OrioleKnob.Bass].Value, q[OrioleKnob.Middle].Value, q[OrioleKnob.Treble].Value,
                buf.Length, SampleRate);
            if (p.HalfPower != oHalf)
            {
                // the other pair of rails: start it from rest
                oHalf = p.HalfPower;
                if (oHalf) oPaHalf.Reset(); else oPa.Reset();
            }
            oPa.Set(OriolePresence, 0);
            oPaHalf.Set(OriolePresence, 0);
            // DIRTY's VOLUME is its channel master; CLEAN's VOLUME sits inside the preamp
            double vol = q[OrioleKnob.Volume].Value;
            tVol = oDirty ? Db(-16 + 26 * vol) * Math.Min(vol * 8, 1) * OrioleDirtyMakeup : OrioleCleanMakeup;
            double a = q[OrioleKnob.Attenuator].Value;
            tAtt = a * a;
            tRev = OrioleReverb * Math.Pow(q[OrioleKnob.Reverb].Value, 1.6);
        }
        bool mOd = chNow == Channel.MynaOverdrive;
        bool mCrunch = p.MynaCrunch;
        if (isM)
        {
            var q = p.Myna;
            myna.Set(q[MynaKnob.NormalGain].Value, q[MynaKnob.OverdriveGain].Value, p.MynaBright, p.MynaOdBright, buf.Length, SampleRate);
            mPa.Set(q[MynaKnob.Presence].Value, q[MynaKnob.Depth].Value);
            mTone.Set(q[MynaKnob.Treble].Value, q[MynaKnob.Middle].Value, q[MynaKnob.Bass].Value);
            // each channel's VOLUME is its master, with LEAD II's MASTER taper; MASTER sets both, 0 dB at 7.5
            double vol = q[mOd ? MynaKnob.OverdriveVolume : MynaKnob.NormalVolume].Value;
            tVol = Db(-16 + 26 * vol) * Math.Min(vol * 8, 1);
            double a = q[MynaKnob.Master].Value;
            tAtt = Db(30 * (a - 0.75)) * Math.Min(a * 8, 1);
        }
        int nCh = isN ? chNow - Channel.NightjarClean : 0;
        if (isN)
        {
            var q = p.Nightjar;
            double K(int k) => q[NightjarKnob.Idx(nCh, k)].Value;
            nightjar.Set(q[NightjarKnob.Idx(0, NightjarKnob.Gain)].Value, q[NightjarKnob.Idx(1, NightjarKnob.Gain)].Value,
                q[NightjarKnob.Idx(2, NightjarKnob.Gain)].Value, buf.Length, SampleRate);
            // the selected channel's PRESENCE is switched into the feedback loop
            nPa.Set(K(NightjarKnob.Presence), NightjarDepth);
            nTone[nCh].Set(K(NightjarKnob.High), K(NightjarKnob.Mid), K(NightjarKnob.Low));
            // each channel's VOLUME is its master (there is no other), with LEAD II's MASTER taper
            double vol = K(NightjarKnob.Volume);
            tVol = Db(-16 + 26 * vol) * Math.Min(vol * 8, 1);
        }
        if (isS)
        {
            int c = chNow - Channel.SilverbirdCh1;
            var q = p.Silverbird;
            double K(int k) => q[SilverbirdKnob.Idx(c, k)].Value;
            int mode = Math.Clamp(p.SbMode[c], 0, c == 0 ? 1 : 2);
            bool modern = c > 0 && mode == Silverbird.Modern;
            silverbird.Set(c, new(K(SilverbirdKnob.Gain), K(SilverbirdKnob.Treble), K(SilverbirdKnob.Mid), K(SilverbirdKnob.Bass), K(SilverbirdKnob.Presence), mode, p.SbSpongy), buf.Length, SampleRate);
            int valves = p.SbEL34 ? 1 : 0;
            if (valves != sEL34) { sEL34 = valves; sPa[valves].Reset(); }
            var power = new Silverbird.Power(modern, p.SbHalf[c], p.SbTube[c], p.SbSpongy);
            if (sPower != (valves, power))
            {
                sPower = (valves, power);
                sPa[valves].Rewire(Silverbird.Voice(valves == 1 ? Silverbird.RectoEL34 : Silverbird.Recto6L6, power));
            }
            // MODERN has PRESENCE in the preamp instead
            sPa[valves].Set(modern ? 0 : K(SilverbirdKnob.Presence), 0);
            // the channel's MASTER, then OUTPUT (0 dB at noon); SOLO adds to OUTPUT, so it can't go below it
            double vol = K(SilverbirdKnob.Master), o = q[SilverbirdKnob.Output].Value;
            double solo = p.SbSolo ? SilverbirdSoloDb * q[SilverbirdKnob.Solo].Value : 0;
            tVol = Db(-16 + 26 * vol) * Math.Min(vol * 8, 1) * Db(30 * (o - 0.5) + solo) * Math.Min(o * 8, 1);
        }
        tone.Set(p.Treble.Value, p.Middle.Value, p.Bass.Value);
        if (p.Presence.Value != lastPres || p.Depth.Value != lastRes)
        {
            lastPres = p.Presence.Value; lastRes = p.Depth.Value;
            presence.HighShelf(fsOs, 3000, -3 + 11 * lastPres);
            resonance.Peak(fsOs, 95, 0.9, -2 + 10 * lastRes);
        }
        foreach (var e in osPedals) e.Update();

        double g = p.Gain.Value;
        double gainDb = lastCh switch { Channel.Clean => -10 + 30 * g, Channel.Crunch => -6 + 34 * g, _ => 34 * g };
        // DI level (~0.1-0.3 peak) -> grid volts scale; LEAD II takes real volts at its input jack
        double tGain = isK || isO || isM || isN || isS ? HiGain.InputVolts : Db(gainDb) * 4.0;
        // power amp drive; the MYNA's is its channel VOLUME times its MASTER, ramped as one (as LEAD II's MASTER was)
        double tMaster = isM ? tVol * tAtt : isN || isS ? tVol : Db(-16 + 26 * p.Master.Value);
        double chMakeup = lastCh == Channel.Clean ? 1.6 : 1.0;
        const double toneMakeup = 3.2;

        Span<double> ob = osBuf;
        for (int n = 0; n < buf.Length; n++)
        {
            sGain += smooth * (tGain - sGain);
            sMaster += smooth * (tMaster - sMaster);
            kOperate += smooth * ((p.Standby ? 0.0 : 1.0) - kOperate);
            if (isO)
            {
                sVol += smooth * (tVol - sVol);
                sAtt += smooth * (tAtt - sAtt);
                sRev += smooth * (tRev - sRev);
            }
            os.Up(buf[n], ob);
            for (int k = 0; k < Oversampler.Factor; k++)
            {
                double v = ob[k];
                for (int e = 0; e < osPedals.Length; e++) v = osPedals[e].Run(v);
                v *= sGain;
                if (isS)
                {
                    var (s0, s1) = x2.Up(v);
                    ob[k] = x2.Down(SSample(s0), SSample(s1)) * kOperate;
                    continue;
                }
                if (isN)
                {
                    var (n0, n1) = x2.Up(v);
                    ob[k] = x2.Down(NSample(n0, nCh), NSample(n1, nCh)) * kOperate;
                    continue;
                }
                if (isM)
                {
                    var (m0, m1) = x2.Up(v);
                    ob[k] = x2.Down(MSample(m0, mOd, mCrunch), MSample(m1, mOd, mCrunch)) * kOperate;
                    continue;
                }
                if (isO)
                {
                    var (o0, o1) = x2.Up(v);
                    ob[k] = x2.Down(OSample(o0, oDirty), OSample(o1, oDirty)) * kOperate;
                    continue;
                }
                if (isK)
                {
                    var (k0, k1) = x2.Up(v);
                    ob[k] = x2.Down(KSample(k0), KSample(k1)) * kOperate;
                    continue;
                }
                double first = 0;
                for (int s = 0; s < stageCount; s++)
                {
                    v = stages[s].Process(v);
                    if (s == 0) { v = brightCap.Process(v); first = v; }
                }
                v -= first * blend; // one stage is inverted against the four
                if (lastCh == Channel.Lead) v = lows.Process(v);
                v = tone.Process(v * chMakeup) * toneMakeup;

                // power amp: presence/depth, push-pull saturation with supply sag
                v = resonance.Process(presence.Process(v));
                v = powerHp.Process(v) * sMaster;
                double ceiling = 1.0 / (1 + 0.6 * sagEnv);
                double y = ceiling * Math.Tanh(v / ceiling);
                double ay = Math.Abs(y);
                sagEnv += (ay > sagEnv ? sagAtk : sagRel) * (ay - sagEnv);
                ob[k] = y;
            }
            buf[n] = (float)os.Down(ob);
            if (isO)
            {
                // one base-rate sample of the tank, fed the mean of the 8x samples just run
                tankPrev = tankCur;
                tankCur = tank.Process(tankAcc * (1.0 / (2 * Oversampler.Factor)));
                tankAcc = 0;
                tankSub = 0;
            }
        }
    }

    /// <summary>One ORIOLE sample at its 8x rate: preamp through its VOLUME, the spring return mixed in, the
    /// ATTENUATOR, then the power amp at full or half power.</summary>
    double OSample(double w, bool dirty)
    {
        var pa = oHalf ? oPaHalf : oPa;
        // the preamp's rail sags with the supply
        double t = oriole.Process(w, dirty) * pa.Rail * sVol;
        tankAcc += t;
        double f = tankSub++ * (1.0 / (2 * Oversampler.Factor));
        double wet = tankPrev + f * (tankCur - tankPrev);
        t = (t + wet * sRev) * sAtt;
        return pa.Process(oHp.Process(t));
    }

    /// <summary>One MYNA sample at its 8x rate: preamp, the shared tone stack, the channel's VOLUME and the MASTER,
    /// power amp.</summary>
    double MSample(double w, bool overdrive, bool crunchOn)
    {
        // the preamp's rail droops a little with the power amp's supply, as LEAD II's
        double t = myna.Process(w, overdrive, crunchOn) * mPa.Rail;
        t = mTone.Process(t) * HgToneMakeup;
        return mPa.Process(mHp.Process(t) * sMaster);
    }

    /// <summary>One NIGHTJAR sample at its 8x rate: preamp, the channel's tone stack, its VOLUME, power amp.</summary>
    double NSample(double w, int ch)
    {
        // the preamp's rail droops a little with the power amp's supply, as LEAD II's
        double t = nightjar.Process(w, ch) * nPa.Rail;
        t = nTone[ch].Process(t) * HgToneMakeup;
        return nPa.Process(nHp.Process(t) * sMaster);
    }

    /// <summary>One SILVERBIRD sample at its 8x rate: preamp with its tone stack, the MASTERs, power amp.</summary>
    double SSample(double w)
    {
        var pa = sPa[sEL34];
        double t = silverbird.Process(w) * pa.Rail;
        return pa.Process(sHp.Process(t) * sMaster);
    }

    /// <summary>One K-800 sample at its 8x rate: preamp, tone stack, power amp.</summary>
    double KSample(double w)
    {
        double t = k800.Process(w) * kPa.Rail;
        t = kTone.Process(t) * K800ToneMakeup;
        return kPa.Process(kHp.Process(t) * sMaster);
    }
}
