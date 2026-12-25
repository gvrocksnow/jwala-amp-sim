using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using Jwala.Dsp;

namespace Jwala.UI;

/// <summary>Amp page: the rendered head on its cab, on the pedal pages' slate, with the controls laid over the
/// head's faceplate.</summary>
sealed class AmpPanel : WidgetSurface
{
    readonly RigModel m;
    RectangleF head, cab, power;
    public Func<bool> PowerOn = () => false;
    public event Action PowerClicked;
    /// <summary>The FALCON's STORE (save a preset) and INSERT (go to the effects) buttons.</summary>
    public event Action StoreClicked, InsertClicked;

    static readonly Color Slate = Color.FromArgb(42, 45, 50);
    static readonly Color Print = Color.FromArgb(235, 232, 230, 222);

    // ---- ONYX (a port of the Rust amp page's onyx_page): a two-channel head in the Mark IIC+ style. tools/cut_onyx.py builds
    // its faceplate and sprites from concepts/onyx_H2_2.png and prints these positions as fractions of onyx_head.png.
    /// <summary>VOLUME 1, TREBLE, BASS, MIDDLE, MASTER, LEAD DRIVE, LEAD MASTER.</summary>
    static readonly float[] XKnobX = { 0.1685f, 0.2266f, 0.2848f, 0.3430f, 0.4011f, 0.4593f, 0.5175f };
    const float XRowY = 0.2495f, XKnobTexD = 0.0537f, XKnobD = 0.0414f;
    /// <summary>The knobs' PULL names: their row, their lamps left of the knobs' centres (0: a knob that doesn't pull), their size.</summary>
    static readonly float[] XPullLedDx = { 0.0223f, 0.0195f, 0.0195f, 0, 0.0189f, 0.0189f, 0.0223f };
    const float XPullY = 0.3082f, XPullW = 0.0514f, XPullH = 0.0187f, XLedD = 0.0066f, XLampD = 0.0289f;
    static readonly PointF XLamp = new(0.5839f, 0.1841f), XEq = new(0.5703f, 0.2775f), XStandby = new(0.8494f, 0.2508f), XPower = new(0.8965f, 0.2508f);
    const float XEqThrow = 0.0200f, XEqW = 0.0328f, XToggleD = 0.0622f;
    static readonly float[] XFaderX = { 0.6453f, 0.6827f, 0.7202f, 0.7577f, 0.7951f };
    const float XFaderY0 = 0.2115f, XFaderY1 = 0.2929f, XThumbW = 0.0212f, XThumbH = 0.0319f;
    /// <summary>The head's width relative to the cabinet's: a little over a real Mark IIC+ head's 0.61 (18.5 in on a 30 1/8 in 4x12), to keep the panel readable.</summary>
    const float XWidth = 0.68f;
    /// <summary>Cabinet width relative to the head in the stack render.</summary>
    const float CabW = 1.15f;

    /// <summary>The amp knobs on the ACOUSTIC channel (see Dsp/Acoustic.cs).</summary>
    static readonly string[] AcousticKnobNames = { "BODY", "BASS", "MID", "TREBLE", "AIR", "RESO", "LEVEL" };
    /// <summary>The acoustic channel's switches (see Dsp/Acoustic.cs), as printed over the WREN's toggles.</summary>
    static readonly string[] AcousticSwitches = { "DECAY", "ATTACK", "DYNAMIC" };

    // ---- KESTREL K-800 (a port of the Rust amp page's kestrel_page)
    // The faceplate is the concept render itself (tools/gen_kestrel_panel.py, cut by tools/cut_kestrel.py), with every
    // knob, jack, toggle and the jewel as drawn; the page only adds what moves. Positions are fractions of
    // kestrel_head.png, as printed by tools/cut_kestrel.py.
    /// <summary>PRESENCE BASS MIDDLE TREBLE MASTER PREAMP VOLUME.</summary>
    static readonly float[] KKnobX = { 0.2883f, 0.3584f, 0.4249f, 0.4926f, 0.5585f, 0.6225f, 0.6875f };
    const float KKnobY = 0.7125f, KKnobD = 0.0557f;
    static readonly PointF KJackHigh = new(0.1053f, 0.7494f), KBright = new(0.1627f, 0.7494f), KJackLow = new(0.2206f, 0.7494f),
        KStandby = new(0.7483f, 0.7177f), KPower = new(0.8131f, 0.7177f), KJewel = new(0.8857f, 0.7086f);
    /// <summary>Patches of the render with the switch in its other position (both toggles down, jewel unlit).</summary>
    static readonly float[] KBrightPatch = { 0.1469f, 0.7154f, 0.1785f, 0.7834f }, KStandbyPatch = { 0.7209f, 0.6587f, 0.7757f, 0.7766f }, KPowerPatch = { 0.7857f, 0.6587f, 0.8404f, 0.7766f },
        KJewelPatch = { 0.8594f, 0.6519f, 0.9121f, 0.7653f };
    /// <summary>Jack bore diameter, and the head's width relative to the Onyx head's (it is a taller box).</summary>
    const float KJackD = 0.0135f, KWidth = 0.9f;
    /// <summary>The last channel used on each head, restored when the head switch goes back to it.</summary>
    Channel onyxChannel = Channel.OnyxLead, k800Channel = Channel.K800High;

    // ---- WREN (a port of the Rust amp page's wren_page): the acoustic channel's head. The faceplate is the concept
    // render (concepts/acoustic_W3wren_3mesh_802.png) with its control panel cleared and the lit power lamp kept;
    // tools/cut_wren.py cuts it and prints these positions as fractions of wren_head.png. The knobs and small buttons
    // are the render's own.
    /// <summary>BODY BASS MID TREBLE AIR RESO LEVEL, each where it stands in the render.</summary>
    static readonly float[] WKnobX = { 0.2685f, 0.3401f, 0.4123f, 0.4851f, 0.5583f, 0.6298f, 0.7042f };
    static readonly float[] WKnobY = { 0.8072f, 0.8072f, 0.8079f, 0.8085f, 0.8098f, 0.8111f, 0.8118f };
    /// <summary>DECAY (a brass toggle), ATTACK and DYNAMIC (small push buttons), left of the knobs; BRIGHT,
    /// a brass toggle between the knobs and the lamp.</summary>
    static readonly float[] WSwitchX = { 0.0950f, 0.1457f, 0.2046f };
    const float WBrightX = 0.7783f, WRowY = 0.8092f;
    /// <summary>The labels' centre, and the printed ring-and-dot above each button.</summary>
    const float WLabelY = 0.7025f, WDotY = 0.7490f;
    /// <summary>Fractions of the head's width (tools/cut_wren_knob.py): a knob's cap and skirt (for its shadow), its
    /// sprite with the printed ticks, the turning faces, a button's sprite and the ring-and-dot's.</summary>
    const float WKnobD = 0.0460f, WKnobTexD = 0.0836f, WButtonD = 0.0507f, WDotD = 0.0114f, WButtonFaceD = 0.0240f;
    static readonly float[] WCapD = { 0.0393f, 0.0399f, 0.0393f, 0.0386f, 0.0386f, 0.0393f, 0.0386f };
    static readonly string[] WKnobImg = { "wren_knob0.png", "wren_knob1.png", "wren_knob2.png", "wren_knob3.png", "wren_knob4.png", "wren_knob5.png", "wren_knob6.png" };
    static readonly string[] WCapImg = { "wren_cap0.png", "wren_cap1.png", "wren_cap2.png", "wren_cap3.png", "wren_cap4.png", "wren_cap5.png", "wren_cap6.png" };
    static readonly PointF WLamp = new(0.8613f, 0.7981f);
    /// <summary>The lamp unlit (wren_lamp_off.png), over the render's lit lamp.</summary>
    static readonly float[] WLampPatch = { 0.8309f, 0.7361f, 0.8904f, 0.8577f };
    /// <summary>The lamp lit with its halo (wren_lamp_on.png).</summary>
    static readonly float[] WLampOnPatch = { 0.81188f, 0.69604f, 0.91125f, 0.89911f };
    /// <summary>The head's width relative to the Onyx head's (it is a taller box).</summary>
    const float WWidth = 0.88f;
    /// <summary>A toggle's nut, across the flats, as a fraction of the head's width; and the nut's width in its sprites
    /// (wren_toggle_up.png / _down.png, printed by tools/cut_wren_toggle.py).</summary>
    const float WToggleD = 0.030f, WToggleNut = 0.4167f;
    static readonly Color WPrint = Color.FromArgb(235, 58, 52, 46);

    // ---- ORIOLE (a port of the Rust amp page's oriole_page): a two-channel 100 W head with spring reverb. The
    // faceplate is the concept render (concepts/oriole_G_clean_1403_1503.png) with its panel cleared and the logo
    // kept; tools/cut_oriole.py cuts it and the controls and prints these positions as fractions of oriole_head.png.
    /// <summary>Clean VOLUME TREBLE BASS, dirty GAIN BASS MIDDLE TREBLE VOLUME, ATTENUATOR, REVERB (OrioleKnob order).</summary>
    static readonly float[] OKnobX = { 0.0902f, 0.1611f, 0.2304f, 0.3864f, 0.4590f, 0.5290f, 0.5893f, 0.6519f, 0.7134f, 0.9135f };
    static readonly float[] OKnobY = { 0.6488f, 0.6504f, 0.6519f, 0.6446f, 0.6446f, 0.6433f, 0.6446f, 0.6446f, 0.6506f, 0.6493f };
    /// <summary>A knob's sprite (the knob, and the soft shadow it casts on the panel as the concept has it), the knob
    /// with its skirt (its hit area) and its turning face, as fractions of the head's width.</summary>
    static readonly float[] OKnobTexD = { 0.0859f, 0.0859f, 0.0859f, 0.0859f, 0.0859f, 0.0859f, 0.0859f, 0.0859f, 0.0859f, 0.0969f };
    static readonly float[] OKnobD = { 0.0396f, 0.0396f, 0.0396f, 0.0336f, 0.0336f, 0.0336f, 0.0336f, 0.0336f, 0.0336f, 0.0430f };
    /// <summary>The printed scale round each knob: eleven ticks, 0 to 10, centred on the knob as a whole, from OScaleR out,
    /// short and long (0, 5 and 10). Fractions of the head's width.</summary>
    static readonly float[] OScaleX = { 0.0963f, 0.1672f, 0.2359f, 0.3881f, 0.4601f, 0.5301f, 0.5893f, 0.6514f, 0.7128f, 0.9075f };
    static readonly float[] OScaleY = { 0.6419f, 0.6435f, 0.6450f, 0.6419f, 0.6419f, 0.6405f, 0.6433f, 0.6433f, 0.6421f, 0.6424f };
    static readonly float[] OScaleR = { 0.0271f, 0.0271f, 0.0268f, 0.0223f, 0.0226f, 0.0226f, 0.0230f, 0.0235f, 0.0272f, 0.0328f };
    static readonly float[] OTickShort = { 0.0030f, 0.0030f, 0.0030f, 0.0024f, 0.0024f, 0.0024f, 0.0024f, 0.0024f, 0.0024f, 0.0033f };
    static readonly float[] OTickLong = { 0.0054f, 0.0054f, 0.0054f, 0.0043f, 0.0043f, 0.0043f, 0.0043f, 0.0043f, 0.0043f, 0.0059f };
    static readonly float[] OCapD = { 0.0319f, 0.0319f, 0.0319f, 0.0259f, 0.0259f, 0.0259f, 0.0259f, 0.0259f, 0.0259f, 0.0352f };
    static readonly string[] OKnobNames = { "VOLUME", "TREBLE", "BASS", "GAIN", "BASS", "MIDDLE", "TREBLE", "VOLUME", "ATTENUATOR", "REVERB" };
    /// <summary>The jewel lamp (POWER), the slot toggle (CLEAN up / DIRTY down) and the bat toggle (HALF / STANDBY /
    /// FULL): centres, and their square sprites' widths.</summary>
    static readonly PointF OLamp = new(0.3056f, 0.6446f), OSlot = new(0.7654f, 0.6446f), OBat = new(0.8153f, 0.6446f);
    const float OLampD = 0.0452f, OSlotD = 0.0485f, OBatD = 0.0385f;
    /// <summary>The knob names' row and the CLEAN / DIRTY headings' row; the head's width relative to the Onyx head's.</summary>
    const float OLabelY = 0.5372f, OGroupY = 0.4986f, OWidth = 0.92f;
    static readonly Color OPrint = Color.FromArgb(230, 18, 14, 10);
    Channel orioleChannel = Channel.OrioleDirty;

    // ---- MYNA (a port of the Rust amp page's myna_page): a two-channel 100 W lead head in the SLO style. The
    // faceplate is the concept render (concepts/myna_F_2002.png) with its silver panel cleared and the logo kept;
    // tools/cut_myna.py cuts it and the controls and prints these positions as fractions of myna_head.png.
    /// <summary>NORMAL GAIN VOLUME, OVERDRIVE GAIN VOLUME, BASS MIDDLE TREBLE PRESENCE DEPTH MASTER (MynaKnob order).</summary>
    static readonly float[] MKnobX = { 0.0833f, 0.1375f, 0.2316f, 0.2858f, 0.3471f, 0.4018f, 0.4565f, 0.5111f, 0.5643f, 0.6180f };
    static readonly float[] MKnobY = { 0.7827f, 0.7827f, 0.7827f, 0.7827f, 0.7849f, 0.7836f, 0.7836f, 0.7836f, 0.7849f, 0.7849f };
    /// <summary>A knob's sprite (with its soft contact shadow) and the knob itself (its hit area), fractions of the
    /// head's width; the printed scale's inner radius and its short and long ticks.</summary>
    const float MKnobTexD = 0.0484f, MKnobD = 0.0383f, MScaleR = 0.0202f, MTickShort = 0.0029f, MTickLong = 0.0051f;
    static readonly string[] MKnobNames = { "GAIN", "VOLUME", "GAIN", "VOLUME", "BASS", "MIDDLE", "TREBLE", "PRESENCE", "DEPTH", "MASTER" };
    /// <summary>The NORMAL / OVERDRIVE slot toggle and its sprite's width.</summary>
    static readonly PointF MChannel = new(0.1845f, 0.7827f);
    const float MChannelD = 0.0263f;
    /// <summary>The right section, left to right: BRIGHT, CRUNCH, the jewel lamp, STANDBY, POWER.</summary>
    static readonly float[] MRightX = { 0.6846f, 0.7418f, 0.7995f, 0.8572f, 0.9149f };
    const float MRowY = 0.7830f, MToggleD = 0.0344f, MLampD = 0.0385f;
    /// <summary>The names' row above the controls, the channel headings' row under their knobs; the head's width
    /// relative to the Onyx head's.</summary>
    const float MLabelY = 0.7030f, MGroupY = 0.8693f, MWidth = 0.92f;
    static readonly Color MPrint = Color.FromArgb(230, 16, 16, 18);
    Channel mynaChannel = Channel.MynaOverdrive;
    /// <summary>The tube window with its chrome frame, in myna_head.png pixels (tools/myna_tubes_off.py's FRAME): myna_head_off.png has the
    /// tubes cold there, and the lit head fades in over it with the power.</summary>
    static readonly Rectangle MTubes = new(56, 100, 1552 - 56, 430 - 100);
    /// <summary>How brightly the tubes glow (0 cold, 1 lit; -1 before the first tick), and the tube window on screen.</summary>
    double tubeGlow = -1;
    readonly System.Diagnostics.Stopwatch tubeClock = System.Diagnostics.Stopwatch.StartNew();
    RectangleF tubeRect;

    // ---- NIGHTJAR (a port of the Rust amp page's nightjar_page): a three-channel 100 W head in the 5150III style. The
    // faceplate is the concept render (concepts/nightjar_panel_F_final.png: panel concept F, gloss black with a racing stripe), whose panel carries the knobs and all the print;
    // tools/cut_nightjar.py paints out the pointers, cuts the sprites and prints these positions as fractions of
    // nightjar_head.png.
    /// <summary>The knobs, channel by channel: GAIN LOW MID HIGH VOLUME PRESENCE (NightjarKnob order).</summary>
    static readonly float[] NKnobX = { 0.0713f, 0.1054f, 0.1404f, 0.1753f, 0.2097f, 0.2445f, 0.3202f, 0.3549f, 0.3899f, 0.4243f, 0.4595f, 0.4951f, 0.5698f, 0.6042f, 0.6388f, 0.6733f, 0.7084f, 0.7434f };
    static readonly float[] NKnobY = { 0.8319f, 0.8307f, 0.8300f, 0.8316f, 0.8299f, 0.8322f, 0.8302f, 0.8314f, 0.8340f, 0.8309f, 0.8331f, 0.8302f, 0.8321f, 0.8337f, 0.8307f, 0.8322f, 0.8330f, 0.8325f };
    const float NKnobTexD = 0.0431f, NKnobD = 0.0343f;
    static readonly float[] NSelectX = { 0.2788f, 0.5277f, 0.7765f };
    const float NSelectY = 0.8305f, NSelectD = 0.0265f;
    static readonly PointF NStandby = new(0.8739f, 0.8331f), NPower = new(0.8197f, 0.8577f), NLamp = new(0.8720f, 0.8978f);
    const float NStandbyD = 0.0420f, NPowerD = 0.0277f, NLampD = 0.0155f, NWidth = 0.96f;
    static readonly Color[] NSelectGlow = { Color.FromArgb(51, 255, 89), Color.FromArgb(64, 115, 255), Color.FromArgb(255, 51, 38) };
    Channel nightjarChannel = Channel.NightjarLead;

    // ---- SILVERBIRD (a port of the Rust amp page's silverbird_page): a three-channel 100 W head in the Dual Rectifier
    // style. tools/cut_silverbird.py builds its faceplate and sprites and prints these positions as fractions of
    // silverbird_head.png.
    /// <summary>The knobs in SilverbirdKnob order: each channel's GAIN TREBLE MID BASS PRESENCE MASTER, then OUTPUT, SOLO.</summary>
    static readonly PointF[] SKnobs = { new(0.8139f, 0.2445f), new(0.8139f, 0.3508f), new(0.7683f, 0.3508f), new(0.7228f, 0.3508f), new(0.7228f, 0.2445f), new(0.7683f, 0.2445f), new(0.6190f, 0.2445f), new(0.6190f, 0.3508f), new(0.5735f, 0.3508f), new(0.5279f, 0.3508f), new(0.5279f, 0.2445f), new(0.5735f, 0.2445f), new(0.4241f, 0.2445f), new(0.4241f, 0.3508f), new(0.3786f, 0.3508f), new(0.3331f, 0.3508f), new(0.3331f, 0.2445f), new(0.3786f, 0.2445f), new(0.2536f, 0.3508f), new(0.1816f, 0.3508f) };
    const float SKnobTexD = 0.0339f, SKnobD = 0.0265f, SToggleD = 0.0201f, SLedD = 0.0085f, SLampD = 0.0169f;
    static readonly PointF[] SMode = { new(0.8488f, 0.2497f), new(0.6540f, 0.2497f), new(0.4591f, 0.2497f) };
    static readonly PointF[] SWatt = { new(0.8488f, 0.3560f), new(0.6540f, 0.3560f), new(0.4591f, 0.3560f) };
    static readonly PointF[] SLed = { new(0.8806f, 0.1885f), new(0.6857f, 0.1885f), new(0.4909f, 0.1885f) };
    static readonly PointF SPower = new(0.0884f, 0.3560f), SStandby = new(0.1266f, 0.3560f), SLamp = new(0.1075f, 0.2435f), SSoloLed = new(0.1816f, 0.2910f);
    /// <summary>Each channel's section and its header (a click there selects the channel).</summary>
    static readonly float[] SGroupX = { 0.6974f, 0.5025f, 0.3077f };
    const float SGroupW = 0.1949f, SHeaderY0 = 0.1710f, SHeaderY1 = 0.2035f, SLabelW = 0.0400f, SThrowH = 0.0350f;
    Channel silverbirdChannel = Channel.SilverbirdCh3;

    // ---- IBIS (a port of the Rust amp page's ibis_page): an ivory four-channel head based on the Bogner Ecstasy 104BV, at the size of an Ecstasy 104BV and with its
    // controls standing where that head's do. tools/cut_ibis.py builds its faceplate and sprites from concepts/ibis_E_9105.png and prints
    // these positions as fractions of ibis_head.png.
    /// <summary>The knobs (IbisKnob order, but for the last, PRESENCE, which is on the rear panel).</summary>
    static readonly float[] IKnobX = { 0.4863f, 0.4352f, 0.3831f, 0.3326f, 0.2816f, 0.2305f, 0.1795f, 0.1220f, 0.8700f, 0.8119f, 0.7517f, 0.6996f, 0.6475f, 0.5965f, 0.5443f };
    const float IKnobY = 0.8075f, INameY = 0.7147f, IKnobTexD = 0.0460f, IKnobD = 0.0333f;
    /// <summary>Each channel's two lamps, under its VOLUME and its GAIN.</summary>
    static readonly float[,] ILampX = { { 0.2305f, 0.4863f }, { 0.1795f, 0.4352f }, { 0.5965f, 0.8700f }, { 0.5443f, 0.8119f } };
    const float ILampY = 0.8850f, ILampD = 0.0113f;
    static readonly Color[] ILampGlow = { Color.FromArgb(60, 235, 70), Color.FromArgb(50, 140, 255), Color.FromArgb(255, 50, 45), Color.FromArgb(160, 60, 255) };
    /// <summary>The slide switches: SCOOP, DEPTH and SHIFT (IbisSwitch index), PRE EQ and the BRIGHTs (IbisSelect index).</summary>
    static readonly (float X, int I)[] ISlide2 = { (0.2569f, IbisKnob.Scoop), (0.6228f, IbisKnob.Depth), (0.6733f, IbisKnob.Shift) };
    static readonly (float X, int I)[] ISlide3 = { (0.4605f, IbisKnob.PreEq), (0.4084f, IbisKnob.Bright2), (0.8404f, IbisKnob.Bright3), (0.7824f, IbisKnob.Bright4) };
    const float ISlideY = 0.6925f, ISlideD = 0.0183f;
    /// <summary>Channel 3's and 4's gain mode toggles, over their MODERNs.</summary>
    static readonly float[] IModeX = { 0.8404f, 0.7824f };
    const float IModeY = 0.7825f, IModernY = 0.8809f, IMiniD = 0.0244f, IStandbyD = 0.0334f;
    static readonly PointF IJewel = new(0.0790f, 0.7133f), IStandby = new(0.0790f, 0.8199f), IButton = new(0.9156f, 0.7105f), IBoost = new(0.9156f, 0.7812f);
    /// <summary>The head's width in cabinet widths: 27 in on a 30 3/4 in 4x12.</summary>
    const float IWidth = 0.878f;
    static readonly string[] IToggleImg = { "ibis_toggle_up.png", "ibis_toggle_mid.png", "ibis_toggle_down.png" };
    Channel ibisChannel = Channel.IbisCh3;

    // ---- FALCON (a port of the Rust amp page's falcon_page): a black four-channel head based on the Diezel VH4, at the size of a VH4 and
    // with its controls standing where that head's do. tools/cut_falcon.py prints these positions as fractions of falcon_head.png.
    /// <summary>Channel 1's GAIN, the step to the next channel, and the step to the next knob (down and to the left).</summary>
    static readonly PointF FKnob0 = new(0.2735f, 0.5811f), FKnobStep = new(-0.0289f, 0.0756f);
    const float FKnobDx = 0.1056f, FKnobD = 0.0233f, FMasterD = 0.0267f, FLampY = 0.5062f, FLampD = 0.0178f, FToggleD = 0.0300f, FRockerD = 0.0534f;
    /// <summary>The master section's knobs: VOLUME, MIX, PRESENCE, DEEP; and its buttons: SEND 2, MUTE, STORE, INSERT.</summary>
    static readonly PointF[] FMaster = { new(0.7727f, 0.5895f), new(0.7404f, 0.6699f), new(0.7082f, 0.7503f), new(0.6759f, 0.8308f) };
    static readonly PointF[] FButtons = { new(0.8749f, 0.7295f), new(0.9283f, 0.7295f), new(0.8749f, 0.8322f), new(0.9283f, 0.8322f) };
    static readonly float[] FToggleX = { 0.3224f, 0.4280f };
    static readonly PointF FStandby = new(0.8752f, 0.5596f), FPower = new(0.9286f, 0.5596f);
    /// <summary>The head's width in cabinet widths: 29 in on a 30 3/4 in 4x12.</summary>
    const float FWidth = 0.943f;
    /// <summary>Where a FALCON knob (FalconKnob index) is, and how wide.</summary>
    static (PointF F, float D) FalconKnobAt(int i)
    {
        if (i >= FalconKnob.Master) return (FMaster[i - FalconKnob.Master], FMasterD);
        int c = i / FalconKnob.Row, k = i % FalconKnob.Row;
        return (new(FKnob0.X + c * FKnobDx + k * FKnobStep.X, FKnob0.Y + k * FKnobStep.Y), FKnobD);
    }
    Channel falconChannel = Channel.FalconCh3;
    /// <summary>The slotted plate, in falcon_head.png pixels (tools/cut_falcon.py prints where the cold valves differ).</summary>
    static readonly Rectangle FTubes = new(48, 82, 1748 - 48, 317 - 82);

    const int HeadOnyx = 0, HeadK800 = 1, HeadWren = 2, HeadOriole = 3, HeadMyna = 4, HeadNightjar = 5, HeadSilverbird = 6, HeadIbis = 7, HeadFalcon = 8;
    /// <summary>The order the HEAD dropdown lists the heads in.</summary>
    static readonly int[] HeadOrder = { HeadMyna, HeadNightjar, HeadFalcon, HeadSilverbird, HeadOnyx, HeadIbis, HeadK800, HeadWren, HeadOriole };
    /// <summary>The head that plays the current channel.</summary>
    int CurHead => Channels.IsFalcon(m.Amp.Channel) ? HeadFalcon : Channels.IsIbis(m.Amp.Channel) ? HeadIbis : Channels.IsSilverbird(m.Amp.Channel) ? HeadSilverbird : Channels.IsNightjar(m.Amp.Channel) ? HeadNightjar : Channels.IsMyna(m.Amp.Channel) ? HeadMyna : Channels.IsOriole(m.Amp.Channel) ? HeadOriole : Channels.IsK800(m.Amp.Channel) ? HeadK800 : m.Amp.Channel == Channel.Acoustic ? HeadWren : HeadOnyx;
    bool K800 => CurHead == HeadK800;

    public AmpPanel(RigModel m) { this.m = m; BackColor = Slate; }

    PointF KAt(PointF f) => new(head.X + head.Width * f.X, head.Y + head.Height * f.Y);
    RectangleF KPatch(float[] b) => new(head.X + head.Width * b[0], head.Y + head.Height * b[1], head.Width * (b[2] - b[0]), head.Height * (b[3] - b[1]));
    static readonly Color Ring = Color.FromArgb(110, 255, 255, 255);
    static void HoverRing(Graphics g, PointF c, float d)
    {
        using var pen = new Pen(Ring, 1.4f);
        g.DrawEllipse(pen, Centered(c, d, d));
    }

    /// <summary>The heads offered by the HEAD dropdown: (name, blurb, faceplate image).</summary>
    static readonly (string Name, string Blurb, string Img)[] Heads =
    {
        ("ONYX", "2-channel lead, Mesa/Boogie Mark IIC+", "onyx_head.png"),
        ("KESTREL K-800", "Lead head, Marshall JCM800 2203", "kestrel_head.png"),
        ("WREN", "Acoustic guitar simulator (original design)", "wren_head.png"),
        ("ORIOLE-100", "2-channel, Orange Rockerverb 100", "oriole_head.png"),
        ("MYNA", "2-channel lead, Soldano SLO-100", "myna_head.png"),
        ("NIGHTJAR", "Three-channel 100 W, EVH 5150III 6L6", "nightjar_head.png"),
        ("SILVERBIRD", "Three-channel 100 W, Mesa Dual Rectifier", "silverbird_head.png"),
        ("IBIS", "4-channel, Bogner Ecstasy 104BV", "ibis_head.png"),
        ("FALCON", "4-channel 100 W, Diezel VH4", "falcon_head.png"),
    };
    /// <summary>The HEAD dropdown is open.</summary>
    bool headMenu;

    /// <summary>The HEAD dropdown's button at the top right of the page.</summary>
    static RectangleF HeadButton(Rectangle r) => new(r.Right - 30 - 236, r.Y + 16, 236, 30);

    /// <summary>Dev aid (screenshots): opens the HEAD dropdown.</summary>
    public void OpenHeadMenu() { headMenu = true; Relayout(); }

    /// <summary>Closes the HEAD dropdown (Esc); false if it wasn't open.</summary>
    public bool CloseHeadMenu()
    {
        if (!headMenu) return false;
        headMenu = false;
        Relayout();
        return true;
    }

    /// <summary>A head's faceplate shrunk to fit `b` (aspect kept, centred), on a dark well.</summary>
    void HeadThumb(Graphics g, RectangleF b, string img)
    {
        using (var well = Gfx.Round(b, 3))
        using (var wb = new SolidBrush(Color.FromArgb(16, 16, 18))) g.FillPath(wb, well);
        var im = Assets.Image(img);
        float s = Math.Min((b.Width - 4) / im.Width, (b.Height - 4) / im.Height);
        var h = new RectangleF(b.X + b.Width / 2 - im.Width * s / 2, b.Y + b.Height / 2 - im.Height * s / 2, im.Width * s, im.Height * s);
        g.DrawImage(im, h);
        if (img == "wren_head.png")
        {
            // the WREN's knobs are drawn live too
            float wd = h.Width * WKnobTexD;
            for (int i = 0; i < WKnobX.Length; i++)
                g.DrawImage(Assets.Image(WKnobImg[i]), Centered(new PointF(h.X + h.Width * WKnobX[i], h.Y + h.Height * WKnobY[i]), wd, wd));
            return;
        }
        if (img == "oriole_head.png")
        {
            // the ORIOLE's panel is cleared too: its knobs and faces, toggles and lamp
            PointF oat(PointF f) => new(h.X + h.Width * f.X, h.Y + h.Height * f.Y);
            for (int i = 0; i < OKnobX.Length; i++)
            {
                var c = new PointF(h.X + h.Width * OKnobX[i], h.Y + h.Height * OKnobY[i]);
                g.DrawImage(Assets.Image($"oriole_knob{i}.png"), Centered(c, h.Width * OKnobTexD[i], h.Width * OKnobTexD[i]));
                g.DrawImage(Assets.Image($"oriole_cap{i}.png"), Centered(c, h.Width * OCapD[i], h.Width * OCapD[i]));
            }
            g.DrawImage(Assets.Image("oriole_lamp_on.png"), Centered(oat(OLamp), h.Width * OLampD, h.Width * OLampD));
            g.DrawImage(Assets.Image("oriole_power.png"), Centered(oat(OSlot), h.Width * OSlotD, h.Width * OSlotD));
            g.DrawImage(Assets.Image("oriole_standby.png"), Centered(oat(OBat), h.Width * OBatD, h.Width * OBatD));
            return;
        }
        if (img == "nightjar_head.png")
        {
            // the NIGHTJAR's knobs and print are in the render; light its LEAD channel's SELECT
            var c = new PointF(h.X + h.Width * NSelectX[2], h.Y + h.Height * NSelectY);
            g.DrawImage(Assets.Image("nightjar_select3.png"), Centered(c, h.Width * NSelectD, h.Width * NSelectD));
            return;
        }
        if (img == "silverbird_head.png")
        {
            // the SILVERBIRD's panel is bare: its knobs, toggles and lamps, on channel 3
            void Put(string n, PointF f, float d) => g.DrawImage(Assets.Image(n), Centered(new PointF(h.X + h.Width * f.X, h.Y + h.Height * f.Y), h.Width * d, h.Width * d));
            foreach (var f in SKnobs) { Put("silverbird_knob.png", f, SKnobTexD); Put("silverbird_pointer.png", f, SKnobTexD); }
            foreach (var f in SMode.Concat(SWatt).Append(SPower).Append(SStandby)) Put("silverbird_toggle_up.png", f, SToggleD);
            for (int i = 0; i < 3; i++) Put(i == 2 ? "silverbird_led_on.png" : "silverbird_led_off.png", SLed[i], SLedD);
            Put("silverbird_lamp_on.png", SLamp, SLampD);
            return;
        }
        if (img == "ibis_head.png")
        {
            // the IBIS's panel is bare: its knobs, toggles and lamps, on channel 3
            void I(string n, float fx, float fy, float d) => g.DrawImage(Assets.Image(n), Centered(new PointF(h.X + h.Width * fx, h.Y + h.Height * fy), h.Width * d, h.Width * d));
            foreach (var fx in IKnobX) { I("ibis_knob.png", fx, IKnobY, IKnobTexD); I("ibis_pointer.png", fx, IKnobY, IKnobTexD); }
            for (int j = 0; j < 2; j++) I("ibis_lamp3.png", ILampX[2, j], ILampY, ILampD);
            I("ibis_lamp3.png", IJewel.X, IJewel.Y, ILampD * 1.75f);
            return;
        }
        if (img == "falcon_head.png")
        {
            // the FALCON's knobs are in the render; their pointers and channel 3's lamp
            void F(string n, PointF f, float d) => g.DrawImage(Assets.Image(n), Centered(new PointF(h.X + h.Width * f.X, h.Y + h.Height * f.Y), h.Width * d, h.Width * d));
            for (int i = 0; i < m.Amp.Falcon.Length; i++) { var (f, d) = FalconKnobAt(i); F("falcon_pointer.png", f, d); }
            F("falcon_lamp.png", new(FKnob0.X + 2 * FKnobDx, FLampY), FLampD);
            return;
        }
        if (img == "myna_head.png")
        {
            // the MYNA's panel is cleared too: its knobs, toggles and lamp
            PointF mat(float fx, float fy) => new(h.X + h.Width * fx, h.Y + h.Height * fy);
            float md = h.Width * MKnobTexD;
            for (int i = 0; i < MKnobX.Length; i++) g.DrawImage(Assets.Image($"myna_knob{i}.png"), Centered(mat(MKnobX[i], MKnobY[i]), md, md));
            g.DrawImage(Assets.Image("myna_channel_down.png"), Centered(mat(MChannel.X, MChannel.Y), h.Width * MChannelD, h.Width * MChannelD));
            for (int j = 0; j < MRightX.Length; j++)
            {
                string im2 = j == 2 ? "myna_lamp_on.png" : j >= 3 ? "myna_toggle_up.png" : "myna_toggle_down.png";
                float d2 = h.Width * (j == 2 ? MLampD : MToggleD);
                g.DrawImage(Assets.Image(im2), Centered(mat(MRightX[j], MRowY), d2, d2));
            }
            return;
        }
        if (img != "onyx_head.png") return;
        // the ONYX's panel is bare: its knobs, faders, toggles and lamp
        void X(string n, float fx, float fy, float w, float h2 = 0) => g.DrawImage(Assets.Image(n), Centered(new PointF(h.X + h.Width * fx, h.Y + h.Height * fy), h.Width * w, h.Width * (h2 > 0 ? h2 : w)));
        foreach (var fx in XKnobX) { X("onyx_knob.png", fx, XRowY, XKnobTexD); X("onyx_pointer.png", fx, XRowY, XKnobTexD); }
        foreach (var fx in XFaderX) X("onyx_thumb.png", fx, (XFaderY0 + XFaderY1) / 2, XThumbW, XThumbH);
        X("onyx_lamp_on.png", XLamp.X, XLamp.Y, XLampD);
        X("onyx_toggle_mid.png", XEq.X, XEq.Y, XToggleD);
        foreach (var f in new[] { XStandby, XPower }) X("onyx_toggle_up.png", f.X, f.Y, XToggleD);
    }

    /// <summary>The HEAD dropdown: the current head's thumbnail and name, opening into a list of every head with a
    /// larger thumbnail. Added last, so the open list is over the page and takes its clicks.</summary>
    void ArrangeHeadSelect(Rectangle r)
    {
        int cur = CurHead;
        var br = HeadButton(r);
        W.Add(new CustomWidget
        {
            Bounds = br,
            OnPaint = (g, b, hot, _) =>
            {
                using (var path = Gfx.Round(b, 6))
                {
                    using (var bg = new SolidBrush(headMenu ? Color.FromArgb(51, 51, 54) : hot ? Color.FromArgb(41, 41, 44) : Color.FromArgb(27, 27, 30))) g.FillPath(bg, path);
                    using (var pen = new Pen(Color.FromArgb(110, Gfx.Accent), 1)) g.DrawPath(pen, path);
                }
                var (name, _, img) = Heads[cur];
                HeadThumb(g, new RectangleF(b.X + 4, b.Y + 4, 56, b.Height - 8), img);
                using (var f = Fonts.Get("Segoe UI", 9.5f, FontStyle.Bold))
                using (var tb = new SolidBrush(Gfx.Text))
                    g.DrawString(name, f, tb, new RectangleF(b.X + 68, b.Y, b.Width - 96, b.Height), Gfx.Format(StringAlignment.Near, StringAlignment.Center, true, StringTrimming.EllipsisCharacter));
                using (var af = Fonts.Get("Segoe UI", 10.5f, FontStyle.Bold))
                using (var ab = new SolidBrush(Gfx.Accent))
                    Gfx.DrawText(g, headMenu ? "▴" : "▾", af, ab, new RectangleF(b.Right - 26, b.Y, 20, b.Height));
            },
            OnDown = (_, _) => { headMenu = !headMenu; Relayout(); },
        });
        if (!headMenu) return;

        // a click anywhere else closes the list
        W.Add(new CustomWidget { Bounds = r, OnPaint = (_, _, _, _) => { }, OnDown = (_, _) => CloseHeadMenu() });
        const float row = 52, mw = 320;
        float noticeH = NoticeHeight(mw - 28);
        var mr = new RectangleF(br.Right - mw, br.Bottom + 4, mw, Heads.Length * row + 8 + 14 + noticeH);
        W.Add(new CustomWidget
        {
            Bounds = mr, Reach = 8,
            OnPaint = (g, b, _, _) =>
            {
                using (var sp = Gfx.Round(new RectangleF(b.X + 4, b.Y + 6, b.Width, b.Height), 8))
                using (var sb = new SolidBrush(Color.FromArgb(120, 0, 0, 0))) g.FillPath(sb, sp);
                using var path = Gfx.Round(b, 8);
                using (var bg = new SolidBrush(Color.FromArgb(27, 27, 30))) g.FillPath(bg, path);
                using (var pen = new Pen(Color.FromArgb(71, 71, 74), 1)) g.DrawPath(pen, path);
                // the footer: the trademark notice under the list
                float fy = b.Y + 4 + Heads.Length * row + 6;
                using (var lp = new Pen(Color.FromArgb(18, 255, 255, 255), 1)) g.DrawLine(lp, b.X + 14, fy, b.Right - 14, fy);
                using (var f = Fonts.Get("Segoe UI", 7f))
                using (var tb = new SolidBrush(Color.FromArgb(110, 205, 210, 220)))
                    g.DrawString(TrademarkNotice, f, tb, new RectangleF(b.X + 14, fy + 6, b.Width - 28, noticeH + 2), Gfx.Typo);
            },
        });
        for (int slot = 0; slot < HeadOrder.Length; slot++)
        {
            int idx = HeadOrder[slot];
            var (name, blurb, img) = Heads[idx];
            W.Add(new CustomWidget
            {
                Bounds = new RectangleF(mr.X + 4, mr.Y + 4 + slot * row, mr.Width - 8, row),
                OnPaint = (g, ir, hot, _) =>
                {
                    bool sel = idx == cur;
                    if (sel || hot)
                        using (var path = Gfx.Round(ir, 5))
                        {
                            using (var bg = new SolidBrush(sel ? Color.FromArgb(44, 44, 48) : Color.FromArgb(58, 58, 61))) g.FillPath(bg, path);
                            if (sel) using (var pen = new Pen(Color.FromArgb(70, Gfx.Accent), 1)) g.DrawPath(pen, path);
                        }
                    HeadThumb(g, new RectangleF(ir.X + 6, ir.Y + 6, 86, row - 12), img);
                    float tx = ir.X + 102, tw = ir.Right - tx - 22;
                    var fmt = Gfx.Format(StringAlignment.Near, StringAlignment.Center, true, StringTrimming.EllipsisCharacter);
                    using (var f = Fonts.Get("Segoe UI", 9.5f, FontStyle.Bold))
                    using (var tb = new SolidBrush(sel ? Color.White : Gfx.Text))
                        g.DrawString(name, f, tb, new RectangleF(tx, ir.Y + 8, tw, 18), fmt);
                    using (var f = Fonts.Get("Segoe UI", 7.5f))
                    using (var tb = new SolidBrush(Gfx.Dim))
                        g.DrawString(blurb, f, tb, new RectangleF(tx, ir.Y + 26, tw, 16), fmt);
                    if (sel)
                        using (var f = Fonts.Get("Segoe UI", 9.5f, FontStyle.Bold))
                        using (var ab = new SolidBrush(Gfx.Accent))
                            Gfx.DrawText(g, "✓", f, ab, new RectangleF(ir.Right - 22, ir.Y, 18, row));
                },
                OnDown = (_, _) => { headMenu = false; SwitchHead(idx); Relayout(); },
            });
        }
    }

    void SwitchHead(int to)
    {
        int cur = CurHead;
        if (to == cur) return;
        // remember where this head was, go back to where the other one was (the WREN has one channel)
        if (cur == HeadK800) k800Channel = m.Amp.Channel;
        else if (cur == HeadOnyx) onyxChannel = m.Amp.Channel;
        else if (cur == HeadOriole) orioleChannel = m.Amp.Channel;
        else if (cur == HeadMyna) mynaChannel = m.Amp.Channel;
        else if (cur == HeadNightjar) nightjarChannel = m.Amp.Channel;
        else if (cur == HeadSilverbird) silverbirdChannel = m.Amp.Channel;
        else if (cur == HeadIbis) ibisChannel = m.Amp.Channel;
        else if (cur == HeadFalcon) falconChannel = m.Amp.Channel;
        m.Amp.Channel = to switch { HeadK800 => k800Channel, HeadWren => Channel.Acoustic, HeadOriole => orioleChannel, HeadMyna => mynaChannel, HeadNightjar => nightjarChannel, HeadSilverbird => silverbirdChannel, HeadIbis => ibisChannel, HeadFalcon => falconChannel, _ => onyxChannel };
        Relayout();
    }

    void ArrangeKestrel(Rectangle r)
    {
        var headImg = Assets.Image("kestrel_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float kw = hw * KWidth;
        head = new RectangleF(r.X + (r.Width - kw) / 2, r.Y + 96, kw, kw * headImg.Height / headImg.Width);
        float cw = hw * CabW;
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);

        // the knobs are the render's own; a pointer shows where each is set. VOLUME is the rig's OUTPUT level.
        float kd = kw * KKnobD;
        var knobs = new[] { m.Amp.Presence, m.Amp.Bass, m.Amp.Middle, m.Amp.Treble, m.Amp.Master, m.Amp.Gain, m.Amp.Output };
        for (int i = 0; i < knobs.Length; i++)
            W.Add(new KnobWidget(knobs[i], null) { Bounds = Centered(KAt(new PointF(KKnobX[i], KKnobY)), kd, kd), ShadowBaked = true, PointerFrom = 0.12f, PointerTo = 0.47f, PointerWidth = 0.045f });

        // input jacks: the selected one has the guitar's plug in it
        float jd = kw * KJackD;
        foreach (var (pos, ch) in new[] { (KJackHigh, Channel.K800High), (KJackLow, Channel.K800Low) })
        {
            var c = KAt(pos);
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, jd * 2.6f, jd * 2.6f),
                OnPaint = (g, _, hot, _) =>
                {
                    if (m.Amp.Channel == ch)
                    {
                        // a chrome sleeve filling the bore, the plug's black barrel inside it
                        var jr = Centered(c, jd * 1.3f, jd * 1.3f);
                        using (var sh = new SolidBrush(Color.FromArgb(120, 0, 0, 0))) g.FillEllipse(sh, RectangleF.Inflate(jr, jd * 0.12f, jd * 0.12f));
                        using (var sl = new LinearGradientBrush(jr, Color.FromArgb(236, 236, 234), Color.FromArgb(112, 112, 116), 90f)) g.FillEllipse(sl, jr);
                        var br = RectangleF.Inflate(jr, -jd * 0.28f, -jd * 0.28f);
                        using (var bb = new LinearGradientBrush(br, Color.FromArgb(78, 78, 82), Color.FromArgb(10, 10, 12), 90f)) g.FillEllipse(bb, br);
                    }
                    if (hot) HoverRing(g, c, jd * 2.6f);
                },
                // the plug moves from the other jack: repaint the page, not just this jack
                OnDown = (_, s) => { m.Amp.Channel = ch; s.Invalidate(); },
            });
        }

        // BRIGHT: the mini toggle, up when on
        {
            var c = KAt(KBright);
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, jd * 2.6f, jd * 2.6f),
                OnPaint = (g, _, hot, _) =>
                {
                    // the render has the mini toggle up (on), the patch down
                    if (!m.Amp.Bright) g.DrawImage(Assets.Image("kestrel_bright_off.png"), KPatch(KBrightPatch));
                    if (hot) HoverRing(g, c, jd * 2.6f);
                },
                OnDown = (_, _) => m.Amp.Bright = !m.Amp.Bright,
            });
        }

        // STANDBY (the big black toggle): the render has it up, the patch down
        var sb = KPatch(KStandbyPatch);
        W.Add(new CustomWidget
        {
            Bounds = sb,
            OnPaint = (g, b, hot, _) =>
            {
                if (m.Amp.Standby) g.DrawImage(Assets.Image("kestrel_standby_off.png"), b);
                if (hot) HoverRing(g, KAt(KStandby), b.Width * 0.9f);
            },
            OnDown = (_, _) => m.Amp.Standby = !m.Amp.Standby,
        });

        // POWER (the chrome toggle) and the jewel: the audio switch
        var pw = KPatch(KPowerPatch);
        var jw = KPatch(KJewelPatch);
        power = RectangleF.Union(pw, jw);
        W.Add(new CustomWidget
        {
            Bounds = power,
            Hit = pw,
            OnPaint = (g, _, hot, _) =>
            {
                if (!PowerOn())
                {
                    g.DrawImage(Assets.Image("kestrel_power_off.png"), pw);
                    g.DrawImage(Assets.Image("kestrel_jewel_off.png"), jw);
                }
                else
                {
                    var jc = KAt(KJewel);
                    var gr = Centered(jc, kw * 0.05f, kw * 0.05f);
                    using var gp = new GraphicsPath();
                    gp.AddEllipse(gr);
                    using var pb = new PathGradientBrush(gp) { CenterColor = Color.FromArgb(90, 255, 40, 30), SurroundColors = new[] { Color.FromArgb(0, 255, 40, 30) }, FocusScales = new PointF(0.15f, 0.15f) };
                    g.FillEllipse(pb, gr);
                }
                if (hot) HoverRing(g, KAt(KPower), pw.Width * 0.9f);
            },
            OnDown = (_, _) => PowerClicked?.Invoke(),
        });
        W.Add(new CustomWidget { Bounds = jw, OnPaint = (_, _, _, _) => { }, OnDown = (_, _) => PowerClicked?.Invoke() });
    }

    void ArrangeWren(Rectangle r)
    {
        var headImg = Assets.Image("wren_head.png");
        var cabImg = Assets.Image("wren_cab.png");
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float ww = hw * WWidth;
        head = new RectangleF(r.X + (r.Width - ww) / 2, r.Y + 96, ww, ww * headImg.Height / headImg.Width);
        float cw = hw * CabW;
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);

        // the render's knobs: body, ticks and index line stay put, the cap's face turns with the value
        var knobs = m.Amp.HeadKnobs;
        for (int i = 0; i < knobs.Length; i++)
            W.Add(new KnobWidget(knobs[i], Assets.Image(WKnobImg[i]))
            {
                Bounds = Centered(At(WKnobX[i], WKnobY[i]), ww * WKnobD, ww * WKnobD), ImgScale = WKnobTexD / WKnobD,
                Face = Assets.Image(WCapImg[i]), FaceScale = WCapD[i] / WKnobD, ShadowBaked = true,
            });

        // DECAY and BRIGHT: the brass toggle render, bat up when on. ATTACK and DYNAMIC: the concept's clear button,
        // glowing white when on
        float nut = ww * WToggleD, sd = nut / 1.25f;
        void Toggle(float fx, Func<bool> get, Action flip, bool button = false)
        {
            var c = At(fx, WRowY);
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, sd * 2.4f, sd * 2.4f),
                OnPaint = (g, _, hot, _) =>
                {
                    float ts = button ? ww * WButtonD : nut / WToggleNut;
                    var img = button ? (get() ? "wren_button_on.png" : "wren_button_off.png") : (get() ? "wren_toggle_up.png" : "wren_toggle_down.png");
                    g.DrawImage(Assets.Image(img), Centered(c, ts, ts));
                    if (hot) using (var pen = new Pen(Color.FromArgb(140, WPrint), 1.4f)) g.DrawEllipse(pen, Centered(c, sd * 2.4f, sd * 2.4f));
                },
                OnDown = (_, _) => flip(),
            });
        }
        Toggle(WSwitchX[0], () => m.Amp.Decay, () => m.Amp.Decay = !m.Amp.Decay);
        Toggle(WSwitchX[1], () => m.Amp.Attack, () => m.Amp.Attack = !m.Amp.Attack, true);
        Toggle(WSwitchX[2], () => m.Amp.Dynamic, () => m.Amp.Dynamic = !m.Amp.Dynamic, true);
        Toggle(WBrightX, () => m.Amp.Bright, () => m.Amp.Bright = !m.Amp.Bright);

        // power: the lamp lit and glowing, or put out
        var lc = At(WLamp.X, WLamp.Y);
        var lamp = Centered(lc, ww * 0.05f, ww * 0.05f);
        var patch = KPatch(WLampPatch);
        var lit = KPatch(WLampOnPatch);
        power = lit;
        W.Add(new CustomWidget
        {
            Bounds = lit,
            Hit = lamp,
            OnPaint = (g, _, hot, _) =>
            {
                if (PowerOn()) g.DrawImage(Assets.Image("wren_lamp_on.png"), lit);
                else g.DrawImage(Assets.Image("wren_lamp_off.png"), patch);
                if (hot) using (var pen = new Pen(Color.FromArgb(140, WPrint), 1.4f)) g.DrawEllipse(pen, lamp);
            },
            OnDown = (_, _) => PowerClicked?.Invoke(),
        });
    }

    void PaintWrenStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("WREN: an original acoustic simulator, not based on a real amp; it turns a magnetic-pickup DI into a miked acoustic guitar — drag knobs (Shift = fine, double-click = reset), flip the toggles", sf, sbr, 33, 52, Gfx.Typo);
        HeadLabel(g, r);
        var headImg = Assets.Image("wren_head.png");
        var cabImg = Assets.Image("wren_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);

        // the knobs' shadows on the panel
        float kd = head.Width * WKnobTexD, skirt = head.Width * WKnobD;
        SoftShadows.Cast(g, r.Size, og =>
        {
            using var black = new SolidBrush(Color.Black);
            for (int i = 0; i < WKnobX.Length; i++)
            {
                var c = At(WKnobX[i], WKnobY[i]);
                og.FillEllipse(black, Centered(new PointF(c.X + skirt * 0.04f, c.Y - skirt * 0.05f), skirt, skirt));
            }
            float bd = head.Width * WButtonFaceD;
            foreach (var fx in new[] { WSwitchX[1], WSwitchX[2] }) og.FillEllipse(black, Centered(At(fx, WRowY), bd, bd));
        }, og => og.DrawImage(headImg, head), new[]
        {
            new SoftShadows.Term(kd * 0.03f, kd * 0.04f, kd * 0.03f, 0.5f),
            new SoftShadows.Term(kd * 0.09f, kd * 0.11f, kd * 0.09f, 0.4f),
            new SoftShadows.Term(kd * 0.19f, kd * 0.23f, kd * 0.2f, 0.25f),
        }, down: 1);

        // printing on the panel: labels above the controls, dark on the cream
        float lf = Math.Clamp(head.Width / 140f, 6f, 9.5f);
        float labelY = head.Y + head.Height * WLabelY - lf;
        float dd = head.Width * WDotD;
        foreach (var fx in new[] { WSwitchX[1], WSwitchX[2] }) g.DrawImage(Assets.Image("wren_dot.png"), Centered(At(fx, WDotY), dd, dd));
        using var font = Fonts.Get("Arial", lf, FontStyle.Bold);
        using var ink = new SolidBrush(WPrint);
        void Label(float fx, string s) => g.DrawString(s, font, ink, new RectangleF(At(fx, WRowY).X - 60, labelY, 120, lf * 2), Gfx.CenterNoWrap);
        for (int i = 0; i < WKnobX.Length; i++) Label(WKnobX[i], AcousticKnobNames[i]);
        for (int i = 0; i < WSwitchX.Length; i++) Label(WSwitchX[i], AcousticSwitches[i]);
        Label(WBrightX, "BRIGHT");
        Label(WLamp.X, "POWER");
    }

    void ArrangeOriole(Rectangle r)
    {
        var headImg = Assets.Image("oriole_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float ow = hw * OWidth;
        head = new RectangleF(r.X + (r.Width - ow) / 2, r.Y + 96, ow, ow * headImg.Height / headImg.Width);
        float cw = hw * CabW;
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        PointF at(PointF f) => At(f.X, f.Y);

        // the render's knobs: body and skirt stay put, the face with its pointer turns
        var knobs = m.Amp.Oriole;
        for (int i = 0; i < knobs.Length; i++)
        {
            float d = ow * OKnobD[i];
            W.Add(new KnobWidget(knobs[i], Assets.Image($"oriole_knob{i}.png"))
            {
                Bounds = Centered(At(OKnobX[i], OKnobY[i]), d, d), ImgScale = OKnobTexD[i] / OKnobD[i],
                Face = Assets.Image($"oriole_cap{i}.png"), FaceScale = OCapD[i] / OKnobD[i], ShadowBaked = true,
            });
        }
        void Ring(Graphics g, PointF c, float d)
        {
            using var pen = new Pen(Color.FromArgb(150, 30, 20, 10), 1.4f);
            g.DrawEllipse(pen, Centered(c, d, d));
        }

        // CLEAN / DIRTY: the slot toggle, up for CLEAN
        {
            var c = at(OSlot);
            float d = ow * OSlotD;
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, d, d), Hit = Centered(c, d * 0.8f, d),
                OnPaint = (g, b, hot, _) =>
                {
                    g.DrawImage(Assets.Image(m.Amp.Channel == Channel.OrioleDirty ? "oriole_power_down.png" : "oriole_power.png"), b);
                    if (hot) Ring(g, c, d * 0.9f);
                },
                // the header shows the channel: repaint the page, not just this toggle
                OnDown = (_, s) => { m.Amp.Channel = m.Amp.Channel == Channel.OrioleDirty ? Channel.OrioleClean : Channel.OrioleDirty; s.Invalidate(); },
            });
        }

        // HALF / STANDBY / FULL: the bat toggle left, centre (end-on) or right; each third of it picks its position
        {
            var c = at(OBat);
            float d = ow * OBatD;
            for (int j = 0; j < 3; j++)
            {
                int mode = 2 - j; // left third HALF, centre STANDBY, right FULL
                W.Add(new CustomWidget
                {
                    Bounds = j == 1 ? Centered(c, d * 1.15f, d * 1.15f) : new RectangleF(c.X - d * 0.6f + j * d * 0.4f, c.Y - d * 0.5f, d * 0.4f, d),
                    // the centre paints the whole toggle but must only take clicks on its own third, or it
                    // swallows the HALF third (added before it, so hit-tested after it)
                    Hit = new RectangleF(c.X - d * 0.6f + j * d * 0.4f, c.Y - d * 0.5f, d * 0.4f, d),
                    OnPaint = (g, b, hot, _) =>
                    {
                        if (mode == 1)
                        {
                            string img = m.Amp.Standby ? "oriole_standby_mid.png" : m.Amp.HalfPower ? "oriole_standby_left.png" : "oriole_standby.png";
                            g.DrawImage(Assets.Image(img), Centered(c, d, d));
                        }
                        if (hot) Ring(g, c, d * 1.1f);
                    },
                    OnDown = (_, s) =>
                    {
                        if (mode == 1) m.Amp.Standby = true;
                        else { m.Amp.Standby = false; m.Amp.HalfPower = mode == 2; }
                        s.Invalidate();
                    },
                });
            }
        }

        // POWER: the jewel lit (with a glow) while audio runs
        {
            var c = at(OLamp);
            float d = ow * OLampD;
            power = Centered(c, d * 1.8f, d * 1.8f);
            W.Add(new CustomWidget
            {
                Bounds = power, Hit = Centered(c, d * 0.9f, d * 0.9f),
                OnPaint = (g, b, hot, _) =>
                {
                    bool on = PowerOn();
                    if (on)
                    {
                        using var gp = new GraphicsPath();
                        gp.AddEllipse(b);
                        using var pb = new PathGradientBrush(gp) { CenterColor = Color.FromArgb(110, 255, 250, 230), SurroundColors = new[] { Color.FromArgb(0, 255, 240, 200) }, FocusScales = new PointF(0.2f, 0.2f) };
                        g.FillEllipse(pb, b);
                    }
                    g.DrawImage(Assets.Image(on ? "oriole_lamp_on.png" : "oriole_lamp_off.png"), Centered(c, d, d));
                    if (hot) Ring(g, c, d * 0.95f);
                },
                OnDown = (_, _) => PowerClicked?.Invoke(),
            });
        }
    }

    void PaintOrioleStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("ORIOLE-100: a two-channel 100 W head with spring reverb, based on the Orange Rockerverb 100 — flip the slot toggle for CLEAN or DIRTY, drag knobs (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        HeadLabel(g, r);
        var headImg = Assets.Image("oriole_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);

        // printing on the panel: black on the saffron, names above the knobs and the channel headings above them
        float lf = Math.Clamp(head.Width / 150f, 6f, 9.5f);
        using var font = Fonts.Get("Arial", lf, FontStyle.Bold);
        using var small = Fonts.Get("Arial", lf * 0.85f, FontStyle.Bold);
        using var heading = Fonts.Get("Arial", lf * 1.1f, FontStyle.Bold);
        using var ink = new SolidBrush(OPrint);
        using var rule = new Pen(OPrint, 1.2f);
        // the printed scales (the knobs and their shadows are drawn over them)
        using (var tick = new Pen(OPrint, Math.Max(head.Width * 0.0011f, 1.1f)))
            for (int i = 0; i < OKnobX.Length; i++)
            {
                var sc0 = At(OScaleX[i], OScaleY[i]);
                float r0 = head.Width * OScaleR[i];
                for (int t = 0; t < 11; t++)
                {
                    double a = (-150 + 30 * t) * Math.PI / 180;
                    float len = head.Width * (t % 5 == 0 ? OTickLong[i] : OTickShort[i]);
                    float sn = (float)Math.Sin(a), cs = -(float)Math.Cos(a);
                    g.DrawLine(tick, sc0.X + sn * r0, sc0.Y + cs * r0, sc0.X + sn * (r0 + len), sc0.Y + cs * (r0 + len));
                }
            }
        float labelY = head.Y + head.Height * OLabelY;
        void Text(string s, Font f, float x, float cy, float w = 120) => g.DrawString(s, f, ink, new RectangleF(x - w / 2, cy - f.Size, w, f.Size * 2), Gfx.CenterNoWrap);
        for (int i = 0; i < OKnobX.Length; i++) Text(OKnobNames[i], i == OrioleKnob.Attenuator ? small : font, At(OKnobX[i], 0).X, labelY);
        void Group(int a, int b, string s)
        {
            float x0 = At(OKnobX[a], 0).X, x1 = At(OKnobX[b], 0).X, y = head.Y + head.Height * OGroupY;
            float tw = s.Length * lf * 1.1f + lf * 2, mid = (x0 + x1) / 2;
            g.DrawLine(rule, x0, y, mid - tw / 2, y);
            g.DrawLine(rule, mid + tw / 2, y, x1, y);
            Text(s, heading, mid, y, tw);
        }
        Group(0, 2, "CLEAN");
        Group(3, 7, "DIRTY");
        Text("POWER", font, At(OLamp.X, 0).X, labelY);
        var sc = At(OSlot.X, OSlot.Y);
        float sd = head.Width * OSlotD;
        Text("CLEAN", font, sc.X, sc.Y - sd * 0.5f - lf * 0.8f, 60);
        Text("DIRTY", font, sc.X, sc.Y + sd * 0.5f + lf * 0.8f, 60);
        var bc = At(OBat.X, OBat.Y);
        float bd = head.Width * OBatD;
        Text("STANDBY", font, bc.X, labelY);
        Text("HALF", small, bc.X - bd * 0.55f, bc.Y + bd * 0.5f + lf * 0.8f, 40);
        Text("FULL", small, bc.X + bd * 0.55f, bc.Y + bd * 0.5f + lf * 0.8f, 40);
    }

    void ArrangeMyna(Rectangle r)
    {
        var headImg = Assets.Image("myna_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float mw = hw * MWidth;
        head = new RectangleF(r.X + (r.Width - mw) / 2, r.Y + 96, mw, mw * headImg.Height / headImg.Width);
        float cw = hw * CabW;
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        void Ring(Graphics g, PointF c, float d)
        {
            using var pen = new Pen(Color.FromArgb(150, 20, 20, 24), 1.4f);
            g.DrawEllipse(pen, Centered(c, d, d));
        }

        // the tubes: lit while the power is on, warming up and cooling down over a moment (see Tick)
        AddTubes("myna_head.png", "myna_head_off.png", MTubes);

        // the render's knobs stay put; the white pointer turns on each
        var knobs = m.Amp.Myna;
        var pointer = Assets.Image("myna_pointer.png");
        for (int i = 0; i < knobs.Length; i++)
        {
            float d = mw * MKnobD;
            W.Add(new KnobWidget(knobs[i], Assets.Image($"myna_knob{i}.png"))
            {
                Bounds = Centered(At(MKnobX[i], MKnobY[i]), d, d), ImgScale = MKnobTexD / MKnobD,
                Face = pointer, FaceScale = MKnobTexD / MKnobD, ShadowBaked = true,
            });
        }

        // NORMAL / OVERDRIVE: the slot toggle, up for NORMAL
        {
            var c = At(MChannel.X, MChannel.Y);
            float d = mw * MChannelD;
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, d * 1.2f, d * 1.2f), Hit = Centered(c, d * 0.9f, d),
                OnPaint = (g, b, hot, _) =>
                {
                    g.DrawImage(Assets.Image(m.Amp.Channel == Channel.MynaOverdrive ? "myna_channel_down.png" : "myna_channel_up.png"), Centered(c, d, d));
                    if (hot) Ring(g, c, d);
                },
                // the header shows the channel: repaint the page, not just this toggle
                OnDown = (_, s) => { m.Amp.Channel = m.Amp.Channel == Channel.MynaOverdrive ? Channel.MynaNormal : Channel.MynaOverdrive; s.Invalidate(); },
            });
        }

        // BRIGHT, CRUNCH, STANDBY (up = operate), POWER
        float td = mw * MToggleD;
        void Toggle(int slot, Func<bool> up, Action<WidgetSurface> click)
        {
            var c = At(MRightX[slot], MRowY);
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, td * 1.2f, td * 1.2f), Hit = Centered(c, td, td),
                OnPaint = (g, b, hot, _) =>
                {
                    g.DrawImage(Assets.Image(up() ? "myna_toggle_up.png" : "myna_toggle_down.png"), Centered(c, td, td));
                    if (hot) Ring(g, c, td * 1.05f);
                },
                OnDown = (_, s) => click(s),
            });
        }
        // one BRIGHT toggle: it shows and flips the selected channel's
        Toggle(0, () => m.Amp.Channel == Channel.MynaOverdrive ? m.Amp.MynaOdBright : m.Amp.MynaBright, s =>
        {
            if (m.Amp.Channel == Channel.MynaOverdrive) m.Amp.MynaOdBright = !m.Amp.MynaOdBright; else m.Amp.MynaBright = !m.Amp.MynaBright;
            s.Invalidate();
        });
        Toggle(1, () => m.Amp.MynaCrunch, s => { m.Amp.MynaCrunch = !m.Amp.MynaCrunch; s.Invalidate(); });
        Toggle(3, () => !m.Amp.Standby, s => { m.Amp.Standby = !m.Amp.Standby; s.Invalidate(); });
        Toggle(4, PowerOn, _ => PowerClicked?.Invoke());

        // the jewel: lit (with a glow) while audio runs
        {
            var c = At(MRightX[2], MRowY);
            float d = mw * MLampD;
            power = Centered(c, d * 2f, d * 2f);
            W.Add(new CustomWidget
            {
                Bounds = power, Hit = Centered(c, d * 0.9f, d * 0.9f),
                OnPaint = (g, b, hot, _) =>
                {
                    bool on = PowerOn();
                    if (on)
                    {
                        using var gp = new GraphicsPath();
                        gp.AddEllipse(b);
                        using var pb = new PathGradientBrush(gp) { CenterColor = Color.FromArgb(110, 255, 40, 30), SurroundColors = new[] { Color.FromArgb(0, 255, 40, 30) }, FocusScales = new PointF(0.2f, 0.2f) };
                        g.FillEllipse(pb, b);
                    }
                    g.DrawImage(Assets.Image(on ? "myna_lamp_on.png" : "myna_lamp_off.png"), Centered(c, d, d));
                    if (hot) Ring(g, c, d * 0.95f);
                },
                OnDown = (_, _) => PowerClicked?.Invoke(),
            });
        }
    }

    void ArrangeNightjar(Rectangle r)
    {
        var headImg = Assets.Image("nightjar_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float nw = hw * NWidth;
        head = new RectangleF(r.X + (r.Width - nw) / 2, r.Y + 96, nw, nw * headImg.Height / headImg.Width);
        float cw = hw * CabW;
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        void Ring(Graphics g, PointF c, float d)
        {
            using var pen = new Pen(Color.FromArgb(120, 230, 230, 236), 1.4f);
            g.DrawEllipse(pen, Centered(c, d, d));
        }

        // the knobs are the render's; the pointer turns on each cap
        var knobs = m.Amp.Nightjar;
        var pointer = Assets.Image("nightjar_pointer.png");
        for (int i = 0; i < knobs.Length; i++)
        {
            float d = nw * NKnobD;
            W.Add(new KnobWidget(knobs[i], null)
            {
                Bounds = Centered(At(NKnobX[i], NKnobY[i]), d, d),
                Face = pointer, FaceScale = NKnobTexD / NKnobD, ShadowBaked = true,
            });
        }

        // SELECT: the selected channel's lamp lit
        float sd = nw * NSelectD;
        for (int gi = 0; gi < 3; gi++)
        {
            int k = gi;
            var c = At(NSelectX[k], NSelectY);
            var ch = Channel.NightjarClean + k;
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, sd * 2.4f, sd * 2.4f), Hit = Centered(c, sd, sd),
                OnPaint = (g, b, hot, _) =>
                {
                    if (m.Amp.Channel == ch)
                    {
                        var gl = NSelectGlow[k];
                        using var gp = new GraphicsPath();
                        var gb = Centered(c, sd * 2.2f, sd * 2.2f);
                        gp.AddEllipse(gb);
                        using var pb = new PathGradientBrush(gp) { CenterColor = Color.FromArgb(90, gl), SurroundColors = new[] { Color.FromArgb(0, gl) }, FocusScales = new PointF(0.2f, 0.2f) };
                        g.FillEllipse(pb, gb);
                        g.DrawImage(Assets.Image($"nightjar_select{k + 1}.png"), Centered(c, sd, sd));
                    }
                    if (hot) Ring(g, c, sd * 1.15f);
                },
                // the header shows the channel and the other lamps go out: repaint the page
                OnDown = (_, s) => { m.Amp.Channel = ch; s.Invalidate(); },
            });
        }

        // STANDBY: rocked up to play (as the render has it), down for standby
        {
            var c = At(NStandby.X, NStandby.Y);
            float d = nw * NStandbyD;
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, d * 1.1f, d * 1.1f), Hit = Centered(c, d * 0.65f, d),
                OnPaint = (g, b, hot, _) =>
                {
                    if (m.Amp.Standby) g.DrawImage(Assets.Image("nightjar_standby_down.png"), Centered(c, d, d));
                    if (hot) Ring(g, c, d);
                },
                OnDown = (_, s) => { m.Amp.Standby = !m.Amp.Standby; s.Invalidate(); },
            });
        }

        // POWER (a hit area on the render's switch) and the pilot lamp: lit (with a glow) while audio runs
        {
            var c = At(NPower.X, NPower.Y);
            float d = nw * NPowerD;
            W.Add(new CustomWidget
            {
                Bounds = Centered(c, d * 1.2f, d * 1.2f), Hit = Centered(c, d, d),
                OnPaint = (g, b, hot, _) => { if (hot) Ring(g, c, d * 1.1f); },
                OnDown = (_, _) => PowerClicked?.Invoke(),
            });
        }
        {
            var c = At(NLamp.X, NLamp.Y);
            float d = nw * NLampD;
            power = Centered(c, d * 2.6f, d * 2.6f);
            W.Add(new CustomWidget
            {
                Bounds = power, Hit = Centered(c, d, d),
                OnPaint = (g, b, hot, _) =>
                {
                    if (PowerOn())
                    {
                        using var gp = new GraphicsPath();
                        gp.AddEllipse(b);
                        using var pb = new PathGradientBrush(gp) { CenterColor = Color.FromArgb(110, 255, 40, 30), SurroundColors = new[] { Color.FromArgb(0, 255, 40, 30) }, FocusScales = new PointF(0.2f, 0.2f) };
                        g.FillEllipse(pb, b);
                    }
                    else g.DrawImage(Assets.Image("nightjar_lamp_off.png"), Centered(c, d, d));
                    if (hot) Ring(g, c, d * 1.3f);
                },
                OnDown = (_, _) => PowerClicked?.Invoke(),
            });
        }
    }

    void PaintNightjarStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("NIGHTJAR: a three-channel 100 W head based on the EVH 5150III 100W 6L6 — press SELECT for a channel, drag knobs (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        HeadLabel(g, r);
        var headImg = Assets.Image("nightjar_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);
    }

    static void LampGlow(Graphics g, PointF c, float d, Color col)
    {
        var b = Centered(c, d, d);
        using var gp = new GraphicsPath();
        gp.AddEllipse(b);
        using var pb = new PathGradientBrush(gp) { CenterColor = col, SurroundColors = new[] { Color.FromArgb(0, col) }, FocusScales = new PointF(0.2f, 0.2f) };
        g.FillEllipse(pb, b);
    }

    void ArrangeSilverbird(Rectangle r)
    {
        var headImg = Assets.Image("silverbird_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        var a = m.Amp;
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float sw = hw * 1.06f;
        head = new RectangleF(r.X + (r.Width - sw) / 2, r.Y + 118, sw, sw * headImg.Height / headImg.Width);
        float cw = hw * CabW;
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        void Ring(Graphics g, PointF c, float d)
        {
            using var pen = new Pen(Color.FromArgb(150, 20, 20, 24), 1.4f);
            g.DrawEllipse(pen, Centered(c, d, d));
        }
        float ledD = sw * SLedD;
        void Lamp(Graphics g, PointF c, bool on)
        {
            if (on) LampGlow(g, c, ledD * 3, Color.FromArgb(120, 255, 50, 30));
            g.DrawImage(Assets.Image(on ? "silverbird_led_on.png" : "silverbird_led_off.png"), Centered(c, ledD, ledD));
        }
        void Shade(Graphics g, RectangleF b) { using var br = new SolidBrush(Color.FromArgb(28, 0, 0, 0)); g.FillRectangle(br, b); }

        // the channel headers: lamp lit on the selected one
        for (int i = 0; i < 3; i++)
        {
            var ch = Channel.SilverbirdCh1 + i;
            var led = At(SLed[i].X, SLed[i].Y);
            var p0 = At(SGroupX[i], SHeaderY0);
            var hr = RectangleF.Inflate(new RectangleF(p0.X, p0.Y, sw * SGroupW, head.Height * (SHeaderY1 - SHeaderY0)), -2, -1);
            W.Add(new CustomWidget
            {
                Bounds = hr, Reach = ledD * 1.5f,
                OnPaint = (g, b, hot, _) => { if (hot) Shade(g, hr); Lamp(g, led, a.Channel == ch); },
                OnDown = (_, s) => { a.Channel = ch; s.Invalidate(); },
            });
        }

        var face = Assets.Image("silverbird_pointer.png");
        var knobImg = Assets.Image("silverbird_knob.png");
        float kd = sw * SKnobD;
        for (int i = 0; i < a.Silverbird.Length; i++)
            W.Add(new KnobWidget(a.Silverbird[i], knobImg)
            {
                Bounds = Centered(At(SKnobs[i].X, SKnobs[i].Y), kd, kd),
                ImgScale = SKnobTexD / SKnobD, Face = face, FaceScale = SKnobTexD / SKnobD, ShadowBaked = true,
            });

        // the toggles; `pos` 0 up, 1 centre, 2 down
        float td = sw * SToggleD, th = head.Height * SThrowH;
        void Toggle(PointF c, RectangleF hit, Func<int> pos, Action click) => W.Add(new CustomWidget
        {
            Bounds = Centered(c, td * 1.2f, td * 1.2f), Hit = hit,
            OnPaint = (g, b, hot, _) =>
            {
                g.DrawImage(Assets.Image(pos() switch { 0 => "silverbird_toggle_up.png", 1 => "silverbird_toggle_mid.png", _ => "silverbird_toggle_down.png" }), Centered(c, td, td));
                if (hot) Ring(g, c, td);
            },
            OnDown = (_, s) => { click(); s.Invalidate(); },
        });
        for (int i = 0; i < 3; i++)
        {
            int c = i, n = SilverbirdKnob.Modes[i].Length;
            // the mode toggle, and over it a hit area per position: a click on one or its name throws it there
            var mc = At(SMode[c].X, SMode[c].Y);
            Toggle(mc, Centered(mc, td * 0.5f, td * 0.5f), () => n == 2 ? a.SbMode[c] * 2 : a.SbMode[c], () => { });
            for (int k = 0; k < n; k++)
            {
                int mode = k;
                float bh = 2 * th / n;
                var b0 = new RectangleF(mc.X - td * 0.6f, mc.Y - th + k * bh, td * 0.6f + sw * SLabelW, bh);
                W.Add(new CustomWidget
                {
                    Bounds = b0,
                    OnPaint = (g, b, hot, _) => { if (hot) Shade(g, new RectangleF(mc.X + td * 0.5f, b0.Y, b0.Right - mc.X - td * 0.5f, bh)); },
                    OnDown = (_, s) => { a.SbMode[c] = mode; s.Invalidate(); },
                });
            }
            var wc = At(SWatt[c].X, SWatt[c].Y);
            Toggle(wc, new RectangleF(wc.X - td * 0.6f, wc.Y - th, td * 0.6f + sw * SLabelW, 2 * th), () => a.SbHalf[c] ? 2 : 0, () => a.SbHalf[c] = !a.SbHalf[c]);
        }
        var sc = At(SStandby.X, SStandby.Y);
        Toggle(sc, Centered(sc, td, td * 1.3f), () => a.Standby ? 2 : 0, () => a.Standby = !a.Standby);
        var pc = At(SPower.X, SPower.Y);
        Toggle(pc, Centered(pc, td, td * 1.3f), () => PowerOn() ? 0 : 2, () => PowerClicked?.Invoke());

        // the pilot lamp, lit while audio runs; RefreshPower repaints round it, which takes in the POWER toggle
        var lc = At(SLamp.X, SLamp.Y);
        float ld = sw * SLampD;
        power = Centered(lc, ld * 2.6f, ld * 2.6f);
        W.Add(new CustomWidget
        {
            Bounds = power, Hit = Centered(lc, ld, ld),
            OnPaint = (g, b, hot, _) =>
            {
                bool on = PowerOn();
                if (on) LampGlow(g, lc, ld * 2.6f, Color.FromArgb(110, 255, 40, 30));
                g.DrawImage(Assets.Image(on ? "silverbird_lamp_on.png" : "silverbird_lamp_off.png"), Centered(lc, ld, ld));
            },
            OnDown = (_, _) => PowerClicked?.Invoke(),
        });

        // SOLO: the footswitch's lamp
        var so = At(SSoloLed.X, SSoloLed.Y);
        W.Add(new CustomWidget
        {
            Bounds = new RectangleF(so.X - ledD, so.Y - ledD * 0.8f, ledD * 2 + sw * 0.024f, ledD * 1.6f), Reach = ledD,
            OnPaint = (g, b, hot, _) => { Lamp(g, so, a.SbSolo); if (hot) Ring(g, so, ledD * 1.1f); },
            OnDown = (_, s) => { a.SbSolo = !a.SbSolo; s.Invalidate(); },
        });

        // the rear panel's switches, on a strip above the head
        float x = r.X + 33 + 84, y = r.Y + 78;
        for (int i = 0; i < 3; i++)
        {
            int c = i;
            x = Rear(x, y, $"CH{c + 1} RECTIFIER", "DIODE", "TUBE", () => a.SbTube[c], () => a.SbTube[c] = !a.SbTube[c]);
        }
        x = Rear(x, y, "BIAS", "6L6", "EL34", () => a.SbEL34, () => a.SbEL34 = !a.SbEL34);
        Rear(x, y, "MAINS", "BOLD", "SPONGY", () => a.SbSpongy, () => a.SbSpongy = !a.SbSpongy);
    }

    /// <summary>A two-way switch on the strip for a head's rear panel, its label before it; returns where the next one goes.</summary>
    float Rear(float x, float y, string label, string o0, string o1, Func<bool> get, Action flip)
    {
        float lw;
        using (var f = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold)) lw = TextRenderer.MeasureText(label, f, Size.Empty, TextFormatFlags.NoPadding).Width + 8;
        var all = new RectangleF(x, y, lw + 104, 20);
        var b0 = new RectangleF(x + lw, y, 104, 20);
        W.Add(new CustomWidget
        {
            Bounds = all, Hit = b0,
            OnPaint = (g, b, hot, _) =>
            {
                bool on = get();
                using var f = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold);
                using (var lb = new SolidBrush(Color.FromArgb(196, 200, 208)))
                    g.DrawString(label, f, lb, new RectangleF(all.X, y, lw + 4, 20), Gfx.Format(StringAlignment.Near, StringAlignment.Center, true, StringTrimming.None));
                using (var path = Gfx.Round(b0, 4))
                using (var bg = new SolidBrush(Color.FromArgb(17, 17, 19)))
                using (var pen = new Pen(hot ? Color.FromArgb(190, 236, 238, 244) : Color.FromArgb(50, 255, 255, 255), 1)) { g.FillPath(bg, path); g.DrawPath(pen, path); }
                using (var path = Gfx.Round(new RectangleF(b0.X + (on ? 52 : 0) + 2, y + 2, 48, 16), 3))
                using (var sel = new SolidBrush(Color.FromArgb(196, 200, 208))) g.FillPath(sel, path);
                for (int i = 0; i < 2; i++)
                    using (var tb = new SolidBrush(on == (i == 1) ? Color.FromArgb(16, 16, 18) : Color.FromArgb(150, 154, 162)))
                        Gfx.DrawText(g, i == 0 ? o0 : o1, f, tb, new RectangleF(b0.X + i * 52, y, 52, 20));
            },
            OnDown = (_, s) => { flip(); s.Invalidate(); },
        });
        return x + lw + 104 + 16;
    }

    void PaintSilverbirdStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("SILVERBIRD: a three-channel 100 W head based on the Mesa/Boogie Dual Rectifier — click a channel's name to select it, drag knobs (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        using (var rf = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold))
        using (var rb = new SolidBrush(Gfx.Dim))
            g.DrawString("REAR PANEL", rf, rb, new RectangleF(33, 78, 84, 20), Gfx.Format(StringAlignment.Near, StringAlignment.Center, true, StringTrimming.None));
        HeadLabel(g, r);
        var headImg = Assets.Image("silverbird_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);
    }

    void ArrangeIbis(Rectangle r)
    {
        var headImg = Assets.Image("ibis_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        var a = m.Amp;
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float cw = hw * CabW, sw = cw * IWidth;
        head = new RectangleF(r.X + (r.Width - sw) / 2, r.Y + 118, sw, sw * headImg.Height / headImg.Width);
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        var line = Color.FromArgb(150, 40, 34, 28);
        void Ring(Graphics g, PointF c, float d) { using var pen = new Pen(line, 1.4f); g.DrawEllipse(pen, Centered(c, d, d)); }
        void Frame(Graphics g, RectangleF b) { using var pen = new Pen(Color.FromArgb(130, line)); using var path = Gfx.Round(b, 2); g.DrawPath(pen, path); }
        void Click(RectangleF b, Action<Graphics, RectangleF, bool> paint, Action act, RectangleF? hit = null) =>
            W.Add(new CustomWidget { Bounds = b, Hit = hit ?? RectangleF.Empty, OnPaint = (g, q, hot, _) => paint(g, q, hot), OnDown = (_, s) => { act(); s.Invalidate(); } });

        var face = Assets.Image("ibis_pointer.png");
        var knobImg = Assets.Image("ibis_knob.png");
        const float Tex = IKnobTexD / IKnobD;
        void Dial(int i, PointF c, float d) => W.Add(new KnobWidget(a.Ibis[i], knobImg) { Bounds = Centered(c, d, d), ImgScale = Tex, Face = face, FaceScale = Tex, ShadowBaked = true });
        for (int i = 0; i < IKnobX.Length; i++) Dial(i, At(IKnobX[i], IKnobY), sw * IKnobD);

        // the channels: a click on either lamp, or the VOLUME or GAIN name over it, selects one
        float ld = sw * ILampD;
        for (int i = 0; i < 4; i++)
            for (int j = 0; j < 2; j++)
            {
                int n = i;
                var ch = Channel.IbisCh1 + i;
                var c = At(ILampX[i, j], ILampY);
                Click(Centered(c, ld * 3.2f, ld * 3.2f), (g, _, hot) =>
                {
                    bool on = a.Channel == ch;
                    if (on) LampGlow(g, c, ld * 3.2f, Color.FromArgb(130, ILampGlow[n]));
                    g.DrawImage(Assets.Image(on ? $"ibis_lamp{n + 1}.png" : $"ibis_lamp{n + 1}_off.png"), Centered(c, ld, ld));
                    if (hot) Ring(g, c, ld * 1.25f);
                }, () => a.Channel = ch, new RectangleF(c.X - ld * 1.3f, c.Y - ld * 0.6f, ld * 2.6f, ld * 1.5f));
                Click(Centered(At(ILampX[i, j], INameY), sw * 0.030f, head.Height * 0.028f), (_, _, _) => { }, () => a.Channel = ch);
            }

        // the slides: a click moves one to its next position
        float sd = sw * ISlideD;
        void Slide(float fx, Func<int> pos, Action next)
        {
            var c = At(fx, ISlideY);
            var b = new RectangleF(c.X - sd * 0.52f, c.Y - sd * 0.42f, sd * 1.04f, sd * 1.2f);
            Click(RectangleF.Union(b, Centered(c, sd, sd)), (g, _, hot) =>
            {
                g.DrawImage(Assets.Image($"ibis_slide_{pos()}.png"), Centered(c, sd, sd));
                if (hot) Frame(g, b);
            }, next, b);
        }
        foreach (var (fx, i) in ISlide2) Slide(fx, () => a.IbisSwitch[i] ? 2 : 0, () => a.IbisSwitch[i] = !a.IbisSwitch[i]);
        foreach (var (fx, i) in ISlide3) Slide(fx, () => a.IbisSelect[i], () => a.IbisSelect[i] = (a.IbisSelect[i] + 1) % 3);

        // channel 3's and 4's stacks: a click on a gain mode's position or name throws the toggle there; MODERN is up for on
        float td = sw * IMiniD;
        for (int n = 0; n < 2; n++)
        {
            int mode = IbisKnob.Mode3 + n, modern = IbisKnob.Modern3 + n;
            var c = At(IModeX[n], IModeY);
            float th = td * 0.44f;
            var area = new RectangleF(c.X - sd * 0.52f, c.Y - 1.5f * th - td * 0.05f, sd * 1.04f, th * 3);
            // (painted under its three positions; it takes no clicks itself)
            W.Add(new CustomWidget { Bounds = RectangleF.Union(area, Centered(c, td, td)), Hit = new RectangleF(-9, -9, 1, 1), OnPaint = (g, _, _, _) => g.DrawImage(Assets.Image(IToggleImg[a.IbisSelect[mode]]), Centered(c, td, td)) });
            for (int k = 0; k < 3; k++)
            {
                int pos = k;
                var b = new RectangleF(area.X, area.Y + k * th, area.Width, th);
                Click(b, (g, q, hot) => { if (hot) Frame(g, q); }, () => a.IbisSelect[mode] = pos);
            }
            var mc = At(IModeX[n], IModernY);
            Click(Centered(mc, td, td), (g, _, hot) =>
            {
                g.DrawImage(Assets.Image(IToggleImg[a.IbisSwitch[modern] ? 0 : 2]), Centered(mc, td, td));
                if (hot) Ring(g, mc, td * 0.4f);
            }, () => a.IbisSwitch[modern] = !a.IbisSwitch[modern], new RectangleF(mc.X - sd * 0.52f, mc.Y - td * 0.64f, sd * 1.04f, td * 1.1f));
        }

        // CHANNEL steps through the four; BOOST lights while it is on
        float bd = ld * 1.25f;
        RectangleF Area(PointF c) => new(c.X - sw * 0.016f, c.Y - bd * 1.45f, sw * 0.032f, bd * 2.1f);
        var cc = At(IButton.X, IButton.Y);
        Click(Centered(cc, bd * 1.3f, bd * 1.3f), (g, _, hot) => { g.DrawImage(Assets.Image("ibis_button.png"), Centered(cc, bd, bd)); if (hot) Ring(g, cc, bd * 1.2f); },
            () => a.Channel = Channel.IbisCh1 + (a.Channel - Channel.IbisCh1 + 1) % 4, Area(cc));
        var bc = At(IBoost.X, IBoost.Y);
        Click(Centered(bc, bd * 3, bd * 3), (g, _, hot) =>
        {
            bool on = a.IbisSwitch[IbisKnob.Boost];
            if (on) LampGlow(g, bc, bd * 3, Color.FromArgb(120, ILampGlow[2]));
            g.DrawImage(Assets.Image(on ? "ibis_lamp3.png" : "ibis_lamp3_off.png"), Centered(bc, bd, bd));
            if (hot) Ring(g, bc, bd * 1.2f);
        }, () => a.IbisSwitch[IbisKnob.Boost] = !a.IbisSwitch[IbisKnob.Boost], Area(bc));

        // the jewel is the power switch, lit while audio runs; STANDBY's toggle is up for PLAY
        var jc = At(IJewel.X, IJewel.Y);
        float jd = ld * 1.75f;
        power = Centered(jc, jd, jd);
        Click(Centered(jc, jd * 2.4f, jd * 2.4f), (g, _, hot) =>
        {
            bool on = PowerOn();
            if (on) LampGlow(g, jc, jd * 2.4f, Color.FromArgb(110, ILampGlow[2]));
            g.DrawImage(Assets.Image(on ? "ibis_lamp3.png" : "ibis_lamp3_off.png"), Centered(jc, jd, jd));
            if (hot) Ring(g, jc, jd * 1.12f);
        }, () => PowerClicked?.Invoke(), Centered(jc, jd * 1.2f, jd * 1.2f));
        var sc = At(IStandby.X, IStandby.Y);
        float std = sw * IStandbyD;
        Click(Centered(sc, std, std), (g, _, hot) => { g.DrawImage(Assets.Image(IToggleImg[a.Standby ? 2 : 0]), Centered(sc, std, std)); if (hot) Ring(g, sc, std * 0.4f); },
            () => a.Standby = !a.Standby, Centered(sc, sw * 0.034f, std * 1.5f));

        // the rear panel's PRESENCE, on a strip above the head
        using var f = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold);
        float lw = TextRenderer.MeasureText(a.Ibis[IbisKnob.Presence].Name, f, Size.Empty, TextFormatFlags.NoPadding).Width + 8;
        Dial(IbisKnob.Presence, new PointF(r.X + 33 + 84 + lw + 17, r.Y + 78 + 10), 32);
    }

    void PaintIbisStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("IBIS: a four-channel 100 W EL34 head based on the Bogner Ecstasy 104BV — click a lamp, a VOLUME or a GAIN name for its channel, drag knobs (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        using (var rf = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold))
        using (var rb = new SolidBrush(Gfx.Dim))
            g.DrawString("REAR PANEL", rf, rb, new RectangleF(33, 78, 84, 20), Gfx.Format(StringAlignment.Near, StringAlignment.Center, true, StringTrimming.None));
        using (var kf = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold))
        using (var kb = new SolidBrush(Color.FromArgb(196, 200, 208)))
            foreach (var k in W.OfType<KnobWidget>().Where(k => k.Bounds.Bottom < head.Y + head.Height * 0.1f))
                g.DrawString(k.P.Name, kf, kb, new RectangleF(k.Bounds.X - 100, 78, 92, 20), Gfx.Format(StringAlignment.Far, StringAlignment.Center, true, StringTrimming.None));
        HeadLabel(g, r);
        var headImg = Assets.Image("ibis_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);
    }

    void ArrangeFalcon(Rectangle r)
    {
        var headImg = Assets.Image("falcon_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        var a = m.Amp;
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float cw = hw * CabW, sw = cw * FWidth;
        head = new RectangleF(r.X + (r.Width - sw) / 2, r.Y + 96, sw, sw * headImg.Height / headImg.Width);
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        var line = Color.FromArgb(170, 30, 30, 34);
        void Ring(Graphics g, PointF c, float d) { using var pen = new Pen(line, 1.4f); g.DrawEllipse(pen, Centered(c, d, d)); }
        void Click(RectangleF b, Action<Graphics, bool> paint, Action act, RectangleF hit) =>
            W.Add(new CustomWidget { Bounds = b, Hit = hit, OnPaint = (g, _, hot, _) => paint(g, hot), OnDown = (_, s) => { act(); s.Invalidate(); } });

        // the valves glow while the power is on, STANDBY or not (their heaters stay on)
        AddTubes("falcon_head.png", "falcon_head_off.png", FTubes);

        // the knobs are in the head's image: only their pointers turn
        for (int i = 0; i < a.Falcon.Length; i++)
        {
            var (f, d) = FalconKnobAt(i);
            W.Add(new KnobWidget(a.Falcon[i], null) { Bounds = Centered(At(f.X, f.Y), sw * d, sw * d), Face = Assets.Image("falcon_pointer.png"), ShadowBaked = true });
        }

        // the buttons, lit while on: the channels', then SEND 2, MUTE, STORE (never lit) and INSERT (while a post effect is on)
        float ld = sw * FLampD;
        void Button(PointF f, bool channel, Func<bool> on, Action act)
        {
            var c = At(f.X, f.Y);
            // (with its name: beside a channel's, under the others)
            var hit = channel ? new RectangleF(c.X - ld * 0.6f, c.Y - ld * 0.6f, ld * 2.3f, ld * 1.2f) : new RectangleF(c.X - ld * 0.9f, c.Y - ld * 0.6f, ld * 1.8f, ld * 1.7f);
            Click(Centered(c, ld * 2.2f, ld * 2.2f), (g, hot) =>
            {
                if (on())
                {
                    LampGlow(g, c, ld * 2.2f, Color.FromArgb(100, 255, 40, 30));
                    g.DrawImage(Assets.Image("falcon_lamp.png"), Centered(c, ld, ld));
                }
                if (hot) Ring(g, c, ld * 0.98f);
            }, act, hit);
        }
        for (int i = 0; i < 4; i++)
        {
            var ch = Channel.FalconCh1 + i;
            Button(new(FKnob0.X + i * FKnobDx, FLampY), true, () => a.Channel == ch, () => a.Channel = ch);
        }
        Button(FButtons[0], false, () => a.FalconSwitch[FalconKnob.Send2], () => a.FalconSwitch[FalconKnob.Send2] ^= true);
        Button(FButtons[1], false, () => a.FalconSwitch[FalconKnob.Mute], () => a.FalconSwitch[FalconKnob.Mute] ^= true);
        Button(FButtons[2], false, () => false, () => StoreClicked?.Invoke());
        Button(FButtons[3], false, () => m.Post.Any(e => e.Enabled), () => InsertClicked?.Invoke());

        // the BRIGHTs, up for on
        float td = sw * FToggleD;
        for (int i = 0; i < 2; i++)
        {
            int n = FalconKnob.Bright + i;
            var c = At(FToggleX[i], FLampY);
            Click(Centered(c, td, td), (g, hot) =>
            {
                if (a.FalconSwitch[n]) g.DrawImage(Assets.Image("falcon_toggle_up.png"), Centered(c, td, td));
                if (hot) Ring(g, c, td * 0.72f);
            }, () => a.FalconSwitch[n] ^= true, new RectangleF(c.X - td * 0.4f, c.Y - td * 0.42f, td * 1.5f, td * 0.84f));
        }

        // the rockers: as the head's image has them while the amp plays
        float rd = sw * FRockerD;
        void Rocker(PointF f, Func<bool> off, Action act)
        {
            var c = At(f.X, f.Y);
            var b = Centered(c, rd * 0.5f, rd * 0.88f);
            Click(Centered(c, rd, rd), (g, hot) =>
            {
                if (off()) g.DrawImage(Assets.Image("falcon_rocker.png"), Centered(c, rd, rd));
                if (!hot) return;
                using var pen = new Pen(line, 1.4f);
                using var path = Gfx.Round(b, 3);
                g.DrawPath(pen, path);
            }, act, b);
        }
        Rocker(FStandby, () => a.Standby, () => a.Standby = !a.Standby);
        power = Centered(At(FPower.X, FPower.Y), rd, rd);
        Rocker(FPower, () => !PowerOn(), () => PowerClicked?.Invoke());
    }

    void PaintFalconStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("FALCON: a four-channel 100 W head based on the Diezel VH4 — click a CH lamp for its channel, drag knobs (Shift = fine, double-click = reset). SEND 2 adds MIX as a solo boost, STORE saves a preset, INSERT opens the effects", sf, sbr, 33, 52, Gfx.Typo);
        HeadLabel(g, r);
        var headImg = Assets.Image("falcon_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);
    }

    /// <summary>The part of a head's image where its tubes show (`src`, in its pixels): the page's own head is lit, `off` is the head with them
    /// cold, and the lit one fades in over it with the power.</summary>
    void AddTubes(string litImg, string offImg, Rectangle src)
    {
        var hi = Assets.Image(litImg);
        float sx = head.Width / hi.Width, sy = head.Height / hi.Height;
        tubeRect = new RectangleF(head.X + src.X * sx, head.Y + src.Y * sy, src.Width * sx, src.Height * sy);
        if (tubeGlow < 0) tubeGlow = PowerOn() ? 1 : 0;
        W.Add(new CustomWidget
        {
            Bounds = tubeRect, Hit = RectangleF.Empty,
            OnPaint = (g, b, _, _) =>
            {
                if (tubeGlow >= 1) return; // the page's own head is lit
                g.DrawImage(Assets.Image(offImg), b, src, GraphicsUnit.Pixel);
                if (tubeGlow <= 0) return;
                using var ia = new System.Drawing.Imaging.ImageAttributes();
                ia.SetColorMatrix(new System.Drawing.Imaging.ColorMatrix { Matrix33 = (float)tubeGlow });
                g.DrawImage(hi, Rectangle.Round(b), src.X, src.Y, src.Width, src.Height, GraphicsUnit.Pixel, ia);
            },
        });
    }

    /// <summary>The MYNA's and the FALCON's tubes follow the power: the filaments take a little longer to come up than to fade.</summary>
    public override void Tick()
    {
        double dt = Math.Min(tubeClock.Elapsed.TotalSeconds, 0.1);
        tubeClock.Restart();
        if (CurHead != HeadMyna && CurHead != HeadFalcon || tubeGlow < 0) return;
        bool on = PowerOn();
        double target = on ? 1 : 0;
        if (tubeGlow == target) return;
        double g = tubeGlow + (target - tubeGlow) * (1 - Math.Exp(-dt / (on ? 0.8 : 0.5)));
        tubeGlow = Math.Abs(g - target) < 0.003 ? target : g;
        InvalidateArea(tubeRect);
    }

    void PaintMynaStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("MYNA: a two-channel 100 W lead head based on the Soldano SLO-100 — flip the slot toggle for NORMAL or OVERDRIVE, drag knobs (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        HeadLabel(g, r);
        var headImg = Assets.Image("myna_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);

        // printing on the panel: black on the silver, names above the controls, the channel headings under their knobs
        float lf = Math.Clamp(head.Width / 155f, 6f, 9f);
        using var font = Fonts.Get("Arial", lf, FontStyle.Bold);
        using var tiny = Fonts.Get("Arial", lf * 0.7f, FontStyle.Bold);
        using var ink = new SolidBrush(MPrint);
        using var rule = new Pen(MPrint, 1.1f);
        using (var tick = new Pen(MPrint, Math.Max(head.Width * 0.0011f, 1.1f)))
            for (int i = 0; i < MKnobX.Length; i++)
            {
                var sc0 = At(MKnobX[i], MKnobY[i]);
                float r0 = head.Width * MScaleR;
                for (int t = 0; t < 11; t++)
                {
                    double a = (-150 + 30 * t) * Math.PI / 180;
                    float len = head.Width * (t % 5 == 0 ? MTickLong : MTickShort);
                    float sn = (float)Math.Sin(a), cs = -(float)Math.Cos(a);
                    g.DrawLine(tick, sc0.X + sn * r0, sc0.Y + cs * r0, sc0.X + sn * (r0 + len), sc0.Y + cs * (r0 + len));
                }
            }
        float labelY = head.Y + head.Height * MLabelY;
        void Text(string s, Font f, float x, float cy, float w = 120) => g.DrawString(s, f, ink, new RectangleF(x - w / 2, cy - f.Size, w, f.Size * 2), Gfx.CenterNoWrap);
        for (int i = 0; i < MKnobX.Length; i++) Text(MKnobNames[i], font, At(MKnobX[i], 0).X, labelY);
        void Group(int a, int b, string s)
        {
            float x0 = At(MKnobX[a], 0).X - head.Width * 0.012f, x1 = At(MKnobX[b], 0).X + head.Width * 0.012f, y = head.Y + head.Height * MGroupY;
            float tw = s.Length * lf * 0.95f + lf * 1.6f, mid = (x0 + x1) / 2;
            g.DrawLine(rule, x0, y, mid - tw / 2, y);
            g.DrawLine(rule, mid + tw / 2, y, x1, y);
            Text(s, font, mid, y, tw);
        }
        Group(0, 1, "NORMAL");
        Group(2, 3, "OVERDRIVE");
        // too narrow a gap for the names: short marks just above and below the slot
        var cc = At(MChannel.X, MChannel.Y);
        float cd = head.Width * MChannelD;
        Text("NRM", tiny, cc.X, cc.Y - cd * 0.5f - lf * 0.45f, 40);
        Text("OD", tiny, cc.X, cc.Y + cd * 0.5f + lf * 0.45f, 40);
        string[] right = { "BRIGHT", "CRUNCH", "", "STANDBY", "POWER" };
        for (int j = 0; j < right.Length; j++) if (right[j] != "") Text(right[j], font, At(MRightX[j], 0).X, labelY);
    }

    /// <summary>"HEAD" beside the head dropdown.</summary>
    // The legal notice at the foot of the HEAD dropdown: the real amps the heads are based on are named only to describe them.
    internal const string TrademarkNotice = "Marshall, JCM800, Orange, Rockerverb, Soldano, SLO-100, EVH, 5150III, Mesa/Boogie, Mark IIC+, Dual Rectifier, Bogner, Ecstasy, Diezel and VH4 are trademarks or registered trademarks of their respective owners. They are named only to identify the amps whose sound or design was studied. Jwala is not affiliated with or endorsed by them.";

    // the notice's height wrapped to `width` at 7 pt
    static float NoticeHeight(float width)
    {
        using var bmp = new Bitmap(1, 1);
        using var g = Graphics.FromImage(bmp);
        using var f = Fonts.Get("Segoe UI", 7f);
        return g.MeasureString(TrademarkNotice, f, (int)width, Gfx.Typo).Height;
    }

    static void HeadLabel(Graphics g, Rectangle r)
    {
        var br = HeadButton(r);
        using var hf = Fonts.Get("Segoe UI", 8f, FontStyle.Bold);
        using var hb = new SolidBrush(Gfx.Dim);
        g.DrawString("HEAD", hf, hb, new RectangleF(br.X - 60, br.Y, 52, br.Height), Gfx.Format(StringAlignment.Far, StringAlignment.Center, true));
    }

    void PaintKestrelStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("KESTREL K-800: a 100 W single-channel master-volume lead head based on the Marshall JCM800 2203 — click a jack for the HIGH or LOW input, drag knobs (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        HeadLabel(g, r);
        var headImg = Assets.Image("kestrel_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);
    }

    PointF At(float fx, float fy) => new(head.X + head.Width * fx, head.Y + head.Height * fy);
    static RectangleF Centered(PointF c, float w, float h) => new(c.X - w / 2, c.Y - h / 2, w, h);

    protected override void Arrange(Rectangle r)
    {
        switch (CurHead)
        {
            case HeadK800: ArrangeKestrel(r); break;
            case HeadWren: ArrangeWren(r); break;
            case HeadOriole: ArrangeOriole(r); break;
            case HeadMyna: ArrangeMyna(r); break;
            case HeadNightjar: ArrangeNightjar(r); break;
            case HeadSilverbird: ArrangeSilverbird(r); break;
            case HeadIbis: ArrangeIbis(r); break;
            case HeadFalcon: ArrangeFalcon(r); break;
            default: ArrangeOnyx(r); break;
        }
        ArrangeHeadSelect(r);
    }

    void ArrangeOnyx(Rectangle r)
    {
        var headImg = Assets.Image("onyx_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        var a = m.Amp;
        float hw = Math.Max(600, Math.Min(1400, (r.Width - 100) / CabW));
        float cw = hw * CabW, sw = cw * XWidth;
        head = new RectangleF(r.X + (r.Width - sw) / 2, r.Y + 118, sw, sw * headImg.Height / headImg.Width);
        cab = new RectangleF(r.X + (r.Width - cw) / 2, head.Bottom - head.Height * 0.004f, cw, cw * cabImg.Height / cabImg.Width);
        void Ring(Graphics g, PointF c, float d)
        {
            using var pen = new Pen(Color.FromArgb(150, 235, 238, 245), 1.4f);
            g.DrawEllipse(pen, Centered(c, d, d));
        }

        // each knob's pull: BRIGHT, SHIFT, SHIFT, none, DEEP, LEAD (the channel), BRIGHT
        var pulls = new (Func<bool> Get, Action Flip)[]
        {
            (() => a.OnyxBright, () => a.OnyxBright = !a.OnyxBright), (() => a.OnyxTrebleShift, () => a.OnyxTrebleShift = !a.OnyxTrebleShift),
            (() => a.OnyxBassShift, () => a.OnyxBassShift = !a.OnyxBassShift), (null, null), (() => a.OnyxDeep, () => a.OnyxDeep = !a.OnyxDeep),
            (() => a.Channel == Channel.OnyxLead, () => a.Channel = a.Channel == Channel.OnyxLead ? Channel.OnyxRhythm : Channel.OnyxLead),
            (() => a.OnyxLeadBright, () => a.OnyxLeadBright = !a.OnyxLeadBright),
        };
        var face = Assets.Image("onyx_pointer.png");
        var knobImg = Assets.Image("onyx_knob.png");
        float kd = sw * XKnobD, tex = XKnobTexD / XKnobD, ledD = sw * XLedD;
        for (int i = 0; i < XKnobX.Length; i++)
        {
            var (get, flip) = pulls[i];
            W.Add(new KnobWidget(a.Onyx[i], knobImg) { Bounds = Centered(At(XKnobX[i], XRowY), kd, kd), ImgScale = tex, Face = face, FaceScale = tex, ShadowBaked = true, Pulled = get });
            if (get == null) continue;
            // the pull: its printed name and the lamp beside it
            var c = At(XKnobX[i], XPullY);
            var led = new PointF(c.X - sw * XPullLedDx[i], c.Y);
            var b0 = new RectangleF(led.X - ledD, c.Y - head.Height * XPullH / 2, c.X + sw * (XPullLedDx[i] + 0.004f) - led.X + ledD, head.Height * XPullH);
            W.Add(new CustomWidget
            {
                Bounds = b0, Reach = kd * 1.3f,
                OnPaint = (g, b, hot, _) =>
                {
                    bool on = get();
                    if (hot) using (var br = new SolidBrush(Color.FromArgb(34, 255, 255, 255))) using (var path = Gfx.Round(b0, 3)) g.FillPath(br, path);
                    if (on) LampGlow(g, led, ledD * 2.2f, Color.FromArgb(130, 255, 45, 30));
                    g.DrawImage(Assets.Image(on ? "onyx_led_on.png" : "onyx_led_off.png"), Centered(led, ledD, ledD));
                },
                OnDown = (_, s) => { flip(); s.Invalidate(); },
            });
        }

        // the toggles; `pos` 0 up, 1 centre, 2 down
        float td = sw * XToggleD, nut = td * 0.36f;
        void Toggle(PointF c, RectangleF hit, Func<int> pos, Action click) => W.Add(new CustomWidget
        {
            Bounds = Centered(c, td, td), Hit = hit,
            OnPaint = (g, b, hot, _) =>
            {
                g.DrawImage(Assets.Image(pos() switch { 0 => "onyx_toggle_up.png", 1 => "onyx_toggle_mid.png", _ => "onyx_toggle_down.png" }), Centered(c, td, td));
                if (hot) Ring(g, c, nut * 1.1f);
            },
            OnDown = (_, s) => { click(); s.Invalidate(); },
        });
        // the EQ's: a click on a position or its name throws it there
        var ec = At(XEq.X, XEq.Y);
        float th = head.Height * XEqThrow;
        Toggle(ec, RectangleF.Empty, () => a.OnyxEq, () => { });
        for (int k = 0; k < 3; k++)
        {
            int pos = k;
            var b0 = new RectangleF(ec.X - nut * 0.6f, ec.Y + (k - 1.5f) * th, nut * 0.6f + sw * XEqW, th);
            W.Add(new CustomWidget
            {
                Bounds = b0,
                OnPaint = (g, b, hot, _) =>
                {
                    if (!hot) return;
                    using var br = new SolidBrush(Color.FromArgb(34, 255, 255, 255));
                    g.FillRectangle(br, RectangleF.FromLTRB(ec.X + nut * 0.62f, b0.Y, b0.Right, b0.Bottom));
                },
                OnDown = (_, s) => { a.OnyxEq = pos; s.Invalidate(); },
            });
        }
        for (int i = 0; i < XFaderX.Length; i++)
        {
            var p0 = At(XFaderX[i], XFaderY0);
            W.Add(new PanelFader(a.Onyx[OnyxKnob.Eq + i], p0.X, p0.Y, At(0, XFaderY1).Y, sw * XThumbW, sw * XThumbH));
        }
        var sc = At(XStandby.X, XStandby.Y);
        Toggle(sc, Centered(sc, nut * 1.2f, td * 0.95f), () => a.Standby ? 2 : 0, () => a.Standby = !a.Standby);
        var pc = At(XPower.X, XPower.Y);
        Toggle(pc, Centered(pc, nut * 1.2f, td * 0.95f), () => PowerOn() ? 0 : 2, () => PowerClicked?.Invoke());

        // the pilot lamp, lit while audio runs; RefreshPower repaints from it to the POWER toggle
        var lc = At(XLamp.X, XLamp.Y);
        float ld = sw * XLampD;
        power = RectangleF.Union(Centered(lc, ld, ld), Centered(pc, td, td));
        W.Add(new CustomWidget
        {
            Bounds = Centered(lc, ld * 2.2f, ld * 2.2f), Hit = Centered(lc, ld, ld),
            OnPaint = (g, b, hot, _) =>
            {
                bool on = PowerOn();
                if (on) LampGlow(g, lc, ld * 2.2f, Color.FromArgb(110, 255, 40, 30));
                g.DrawImage(Assets.Image(on ? "onyx_lamp_on.png" : "onyx_lamp_off.png"), Centered(lc, ld, ld));
            },
            OnDown = (_, _) => PowerClicked?.Invoke(),
        });

        // the rear panel's PRESENCE and REVERB, and the SIMUL / CLASS A switch, on a strip above the head
        float x = r.X + 33 + 84, y = r.Y + 78;
        x = Rear(x, y, "POWER AMP", "SIMUL", "CLASS A", () => a.OnyxClassA, () => a.OnyxClassA = !a.OnyxClassA);
        foreach (var kn in new[] { OnyxKnob.Presence, OnyxKnob.Reverb })
        {
            using var f = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold);
            float lw = TextRenderer.MeasureText(a.Onyx[kn].Name, f, Size.Empty, TextFormatFlags.NoPadding).Width + 8;
            W.Add(new KnobWidget(a.Onyx[kn], knobImg) { Bounds = Centered(new PointF(x + lw + 17, y + 10), 32, 32), ImgScale = tex, Face = face, FaceScale = tex, ShadowBaked = true });
            x += lw + 34 + 20;
        }
    }

    protected override void PaintStatic(Graphics g)
    {
        if (K800) { PaintKestrelStatic(g); return; }
        if (CurHead == HeadWren) { PaintWrenStatic(g); return; }
        if (CurHead == HeadOriole) { PaintOrioleStatic(g); return; }
        if (CurHead == HeadMyna) { PaintMynaStatic(g); return; }
        if (CurHead == HeadNightjar) { PaintNightjarStatic(g); return; }
        if (CurHead == HeadSilverbird) { PaintSilverbirdStatic(g); return; }
        if (CurHead == HeadIbis) { PaintIbisStatic(g); return; }
        if (CurHead == HeadFalcon) { PaintFalconStatic(g); return; }
        PaintOnyxStatic(g);
    }

    void PaintOnyxStatic(Graphics g)
    {
        var r = View;
        using (var bg = new SolidBrush(Slate)) g.FillRectangle(bg, r);
        using (var tf = Fonts.Get("Segoe UI Semibold", 15f))
        using (var tb = new SolidBrush(Color.FromArgb(240, 242, 245)))
            g.DrawString("AMPLIFIER", tf, tb, 30, 20, Gfx.Typo);
        using (var sf = Fonts.Get("Segoe UI", 9f))
        using (var sbr = new SolidBrush(Color.FromArgb(150, 205, 210, 220)))
            g.DrawString("ONYX: a two-channel lead head based on the Mesa/Boogie Mark IIC+ — click PULL LEAD to change channel, drag knobs and faders (Shift = fine, double-click = reset)", sf, sbr, 33, 52, Gfx.Typo);
        using (var rf = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold))
        using (var rb = new SolidBrush(Gfx.Dim))
            g.DrawString("REAR PANEL", rf, rb, new RectangleF(33, 78, 84, 20), Gfx.Format(StringAlignment.Near, StringAlignment.Center, true, StringTrimming.None));
        using (var kf = Fonts.Get("Segoe UI", 7.5f, FontStyle.Bold))
        using (var kb = new SolidBrush(Color.FromArgb(196, 200, 208)))
            foreach (var k in W.OfType<KnobWidget>().Where(k => k.Bounds.Bottom < head.Y + head.Height * 0.1f))
                g.DrawString(k.P.Name, kf, kb, new RectangleF(k.Bounds.X - 100, 78, 92, 20), Gfx.Format(StringAlignment.Far, StringAlignment.Center, true, StringTrimming.None));
        HeadLabel(g, r);
        var headImg = Assets.Image("onyx_head.png");
        var cabImg = Assets.Image("amp_cab.png");
        float u = head.Width / 1.6f;
        SoftShadows.Cast(g, r.Size, og => { og.DrawImage(cabImg, cab); og.DrawImage(headImg, head); }, null, new[]
        {
            new SoftShadows.Term(u * 0.012f, u * 0.006f, u * 0.01f, 0.6f),
            new SoftShadows.Term(u * 0.07f, u * 0.035f, u * 0.05f, 0.5f),
            new SoftShadows.Term(u * 0.16f, u * 0.08f, u * 0.16f, 0.4f),
        });
        g.DrawImage(cabImg, cab);
        g.DrawImage(headImg, head);
    }

    public void RefreshPower() => InvalidateArea(RectangleF.Inflate(power, power.Width * 3, power.Width * 3));
}

/// <summary>A fader on a head's panel (the ONYX's EQ): a chrome thumb in a printed slot, with its value beside it while it is
/// touched. Drag it (or click the slot to jump there), wheel for fine steps, double-click for 0 dB.</summary>
sealed class PanelFader : Widget
{
    public readonly Param P;
    readonly float cx, y0, y1, tw, th;
    float grab; bool dragging;

    public PanelFader(Param p, float cx, float y0, float y1, float tw, float th)
    {
        P = p; this.cx = cx; this.y0 = y0; this.y1 = y1; this.tw = tw; this.th = th;
        Bounds = new RectangleF(cx - tw / 2, y0 - th / 2, tw, y1 - y0 + th);
    }

    float ThumbY => y1 - P.Value * (y1 - y0);
    public override RectangleF HitRect => RectangleF.Inflate(Bounds, tw * 0.15f, 2);

    public override void Paint(Graphics g, bool hot, bool pressed)
    {
        float yt = ThumbY;
        g.DrawImage(Assets.Image("onyx_thumb.png"), new RectangleF(cx - tw / 2, yt - th / 2, tw, th));
        if (!hot && !dragging) return;
        using var f = Fonts.Get("Segoe UI", 8.5f, FontStyle.Bold);
        var txt = P.Display;
        float w = g.MeasureString(txt, f, PointF.Empty, Gfx.Typo).Width + 10;
        var rr = new RectangleF(cx - w / 2, Bounds.Bottom + 2, w, 17);
        using var bg = new SolidBrush(Color.FromArgb(dragging ? 235 : 190, 18, 15, 12));
        using var rp = Gfx.Round(rr, 5); g.FillPath(bg, rp);
        using var tb = new SolidBrush(Gfx.Accent);
        g.DrawString(txt, f, tb, rr, Gfx.CenterNoWrap);
    }

    void Set(float y, WidgetSurface s) { P.Value = Math.Clamp((y1 - (y - grab)) / Math.Max(1, y1 - y0), 0, 1); s.Changed(this); }
    public override void Down(MouseEventArgs e, WidgetSurface s)
    {
        dragging = true;
        bool on = Math.Abs(e.Y - ThumbY) <= th * 0.36f;
        grab = on ? e.Y - ThumbY : 0;
        if (!on) Set(e.Y, s);
    }
    public override void Drag(MouseEventArgs e, WidgetSurface s) => Set(e.Y, s);
    public override void Up(MouseEventArgs e, WidgetSurface s) { dragging = false; s.Changed(this); }
    public override void Wheel(int delta, WidgetSurface s)
    {
        float step = (Control.ModifierKeys & Keys.Shift) != 0 ? 0.005f : 0.02f;
        P.Value = Math.Clamp(P.Value + Math.Sign(delta) * step, 0, 1);
        s.Changed(this);
    }
    public override void DoubleClick(WidgetSurface s) { P.Value = P.Default; s.Changed(this); }
}
