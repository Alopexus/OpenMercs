#requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Client,
    [Parameter(Mandatory=$true)][string]$Archive,
    [Parameter(Mandatory=$true)][string]$MechRoot,
    [Parameter(Mandatory=$true)][string]$Output,
    [string[]]$WorldRoots = @(),
    [ValidatePattern('^[a-zA-Z0-9_]+$')][string]$Scene = 'sig2scn1',
    # M6: 'narc' flies the archive's Stalker STK-5M (stk01std): a NARC, two
    # LRM 10s, an ER large laser, four medium lasers and two SRM 6s, every one
    # in fire group 1 as the archive ships it; drawn from the archive's model.
    # 'commando' flies the Commando, drawn remade with its cockpit (the plan's
    # step 10, the second chassis's interior). 'isjenner' flies the JR7-D
    # Jenner, drawn remade: jump jets (jump 5), for the four touches' jets.
    # 'archive' flies any archive configuration -MechConfig names, of any
    # chassis (fla00std, the FLS-7K Flashman with its flamer), drawn as the
    # archive draws it unless a remade package covers its chassis.
    [ValidateSet('catapult','authored','narc','commando','timbrwlf','isjenner','archive')][string]$Mech = 'catapult',
    # Another of -Mech's configurations by its archive name, in place of the
    # one --mech names (tbr01std, the Timber Wolf's A): the same chassis, so
    # the same packages and cockpit. '' flies -Mech's own. Under -Mech
    # archive, the configuration flown (and needed).
    [ValidatePattern('^$|^[a-z0-9]{8}$')][string]$MechConfig = '',
    # M6: the owner's own originals for Classic's mission music
    # (MERCS_ORIGINAL_MUSIC), set under -Preset Classic when the folder exists;
    # '' leaves it unset (the remade set plays).
    [string]$OriginalMusic = (Join-Path $env:USERPROFILE 'Music\Mech2Mercs'),
    # M6: the missiles' aim (MERCS_MISSILE_AIM); '' leaves the rules' column
    # (option 3: the sphere's centre under Enhanced, the original's aim point
    # and arrival under Classic). 'strike' is the arrival striking a Mech.
    [ValidateSet('','sphere','original','strike')][string]$MissileAim = '',
    # R8: the AI over the relief (MERCS_RELIEF_AI); '' leaves the rules'
    # column, the recovered AI under Classic and Enhanced's (an attacking
    # actor closing on a crest that holds its fire) under Enhanced.
    [ValidateSet('','recovered','aware')][string]$ReliefAi = '',
    # A8: when a disable objective is granted (MERCS_DISABLE_ON_LEG); '' leaves
    # the rules' column, the original's missed leg deadline under Classic and
    # also the target's lost leg under Enhanced. 'deadline' or 'leg' sets one.
    [ValidateSet('','deadline','leg')][string]$DisableOnLeg = '',
    # Any other lever, by name: @{ MERCS_TOWER_CROWNS='wall' }. The client starts
    # with no inherited MERCS_ variable, so a lever with no parameter of its own
    # reaches it only through here. Set last: it wins over the preset's and the
    # parameters' values.
    [hashtable]$Levers = @{},
    # A quality level (ADR 0189). Named, the launcher leaves the level's rows
    # to the client instead of setting them itself (MERCS_TEXTURES,
    # MERCS_TERRAIN_VARIETY, MERCS_SLOPE_MATERIALS, MERCS_WINDOWS; it never
    # sets MERCS_SHADOWS) and hands it MERCS_QUALITY, so the flight flies the
    # level: its rows, and the render scale it suggests. -Levers still wins.
    # The remade textures' size is the Graphics page's too then (ADR 0191):
    # MERCS_TEXTURES_SIZE is left unset unless -TextureSize names one.
    # 'page' leaves the same rows unset and names no level, so a flight takes
    # them from the Graphics page (graphics.json), as an installed game does.
    # Empty, the launcher sets those levers as it always has.
    [ValidateSet('','low','medium','high','max','page')][string]$Quality = '',
    [ValidateSet('Enhanced','Classic')][string]$Preset = 'Enhanced',
    [ValidateSet('original','remade')][string]$Assets = 'remade',
    [ValidateSet('original','remade')][string]$Textures = 'original',
    # S7: the sky. Empty takes the preset's (the modern sky under Enhanced,
    # the original's under Classic, Presentation::sky); original, remade (T5)
    # or modern over it (MERCS_SKY).
    [ValidateSet('','original','remade','modern')][string]$Sky = '',
    # W7: what falls round the eye. Empty takes the preset's (the modern
    # near-field pass and the rain maps' lightning under Enhanced, the
    # original's recovered falls under Classic, Presentation::falls); none,
    # recovered or modern over it (MERCS_FALLS). -Lightning off is the
    # comfort switch (MERCS_LIGHTNING); -LightningAt adds a stroke at that
    # many seconds into the mission, for a review (MERCS_LIGHTNING_AT).
    [ValidateSet('','none','recovered','modern')][string]$Falls = '',
    [ValidateSet('','on','off')][string]$Lightning = '',
    [ValidatePattern('^([0-9]+(\.[0-9]+)?)?$')][string]$LightningAt = '',
    # N09: off, or the ground detail's strength (the Options row's number,
    # not metres): 1 is the gentle start, 20-30 the owner's stronger ground.
    # R8: '' (the default) leaves the rules' column, on at 20 under Enhanced
    # (the owner's T1) and the flat floor under Classic.
    [ValidatePattern('^(|off|[0-9]+(\.[0-9]+)?)$')][string]$Relief = '',
    # N09/N16/T5/R8/R9/item 11/item 6: the relief's recipe; 9 is 7 with the
    # space stations and the MercNet arenas held flat and the Solaris arenas
    # raised (the owner on checklist 21; ADR 0048 section 18); 8 is 7 with
    # all three held flat; 7 is 6 with a river's
    # channel and valley where the scene commits a course (bet1scn1); 6 is 5
    # with real cliffs cut through the play area too (risers past the AI's
    # 40 degrees in broken bands, none within a clearing's reach); 5 is 4
    # with ridges, troughs and hills inside the play area too, flat only
    # round what a mission placed;
    # 4 is 3 with the masks' rise at one width (500 m) at every strength and
    # no relief in the Solaris arenas or on the space stations; 3 varies the
    # ground by region (plains, rolling, hills), 2 broadens the forms past the
    # slope cap everywhere, 1 holds the amplitude there (the reviewed build's
    # ground).
    [ValidateSet('1','2','3','4','5','6','7','8','9','10','11')][string]$ReliefRecipe = '11',
    # R8: recipe 5's shapes, '<size>,<sharpness>,<density>' (MERCS_RELIEF_FEATURES;
    # '' the defaults, 1,0.5,0.6). Size scales the features' height and breadth
    # together (0.25-4), sharpness their crests (0-1), density how much ground
    # carries them (0-1); a part left empty keeps its default.
    [ValidatePattern('^([0-9.]*(,[0-9.]*){0,2})?$')][string]$ReliefFeatures = '',
    # R9: recipe 6's cliffs, '<height>,<frequency>,<steepness>' (MERCS_RELIEF_CLIFFS;
    # '' the defaults, 1,0.5,0.5). Height scales the cliffs (0 none, 1 is
    # 15 m at strength 20 on a 4 m class, up to 2), frequency how much of the
    # risers' lines stand as cliffs (0-1), steepness how narrow a riser is
    # (0 12 m, 1 4 m); a part left empty keeps its default.
    [ValidatePattern('^([0-9.]*(,[0-9.]*){0,2})?$')][string]$ReliefCliffs = '',
    [ValidateSet('off','on')][string]$Dressing = 'off',
    # The grassland's grass passes (MERCS_DRESSING_GRASS_GRASSLAND): 8 since
    # round twenty-two, the owner's dense meadow (ADR 0201; 4 before it).
    [ValidateRange(0,8)][int]$GrasslandMultiplier = 8,
    # The grass layer's copies a map (MERCS_DRESSING_GRASS_BUDGET, every
    # biome's map): 0 leaves it unset, the client's default, 1,600,000 on the
    # grassland (the owner's dense meadow, round twenty-two, ADR 0201) and
    # the scatter's 400,000 elsewhere; 400000 with -GrasslandMultiplier 4 is
    # the meadow as it was before.
    [ValidateRange(0,4000000)][int]$GrassBudget = 0,
    # N10: morph (the nested library's geomorph; 'on' means it too), dither
    # (D3b's complementary blocks, the reviewed wave 3 look) or off.
    [ValidateSet('morph','dither','on','off')][string]$PropTransitions = 'morph',
    # N10: the grass tufts' and shrubs' drawn size, one factor or
    # '<grass>,<shrubs>'; the candidates are 1.15, 1.3 and 1.5, and 1 is
    # the reviewed wave 3 size; 1.5 is the owner's (Q27).
    [ValidatePattern('^[0-9]+(\.[0-9]+)?(,[0-9]+(\.[0-9]+)?)?$')][string]$PropScale = '1.5',
    # N21: under the morph, a dead snag draws level 0 at every level (full),
    # keeps every branch as cheaper tubes (kept, the owner's, Q83) or drops
    # the thinnest branches as N10 built them (n10).
    [ValidateSet('full','kept','n10')][string]$PropSnags = 'kept',
    [string]$DressingCache = '',
    # P6: the shipped BC7 blocks, a folder `--probe bc7-bake` filled (MERCS_TEXTURE_COMPRESSION_SHIPPED);
    # empty leaves the client's own (texture-cache-bc7 beside its executable), off reads none.
    [string]$ShippedTextures = '',
    # P6: where -ProbeName bc7-bake bakes the scene's BC7 blocks and its manifest (MERCS_BC7_BAKE_OUT).
    [string]$BakeOut = '',
    # P7: before the run, build the traced textures the shipped folder lists from
    # the archive (mercs-client --prepare-textures, logged to prepare-textures.log).
    [switch]$PrepareTextures,
    # P9: the old texture caches (Q12 of stage 5). In place of the run, list
    # what levels 1 to N would remove (mercs-client --prune-texture-caches N,
    # a dry run, prune-dryrun.log) and stop; -PruneRemove removes them after
    # the listing (prune-remove.log). 2 adds what only a non-default lever
    # reads, 3 the textures only BC7 off reads, held back until the first-run
    # build has finished. Never sky/ or the 1024 textures.
    [ValidateSet('','1','2','3')][string]$PruneTextureCaches = '',
    [switch]$PruneRemove,
    # Record each mission flown into this folder (MERCS_RECORD_FLIGHTS), so a
    # headset fight can be replayed under the instruments.
    [string]$RecordFlights = '',
    [ValidateSet('gpu','cpu')][string]$Renderer = 'gpu',
    [ValidateSet('SelfTest','Flight','Probe')][string]$Mode = 'SelfTest',
    [ValidateSet('linear','nearest')][string]$Filter = 'linear',
    [ValidateSet('on','off')][string]$SheetLod = 'on',
    [ValidateSet('authored','legacy')][string]$SceneLights = 'authored',
    [ValidateSet('linear','srgb')][string]$Light = 'srgb',
    [string]$FogTuning = '2.5',
    [ValidateSet('smooth','linear','haze')][string]$FogCurve = 'smooth',
    [ValidateSet('fog','record')][string]$FogFar = 'fog',
    [string]$FogDistance = '',
    [ValidateSet('on','off')][string]$WindowMaterials = 'on',
    [ValidateSet('mixed','warm')][string]$WindowTints = 'mixed',
    [ValidateSet('off','on')][string]$Mips = 'on',
    [ValidateSet('1024','2048')][string]$TextureSize = '2048',
    [ValidatePattern('^[0-9]+x[0-9]+$')][string]$Resolution = '1920x1080',
    [ValidateRange(1,7200)][int]$TimeoutSeconds = 900,
    [ValidateSet('off','on','stand-in')][string]$Vr = 'off',
    [string]$OpenXrLoader = '',
    [string]$OpenXrRuntime = '',
    [string]$VrHead = 'still',
    [ValidatePattern('^[0-9]+x[0-9]+$')][string]$VrEye = '1024x1024',
    [ValidateRange(1,3600)][int]$VrSeconds = 120,
    [ValidateSet('on','off')][string]$VrHud = 'on',
    # N06: the status HUD follows the head (head) or stays on the cockpit as
    # V5 placed it (cockpit, the control). Distance (metres) and size
    # (degrees) left empty take the saved setting (Options in the headset).
    [ValidateSet('head','cockpit')][string]$VrHudAnchor = 'head',
    [ValidatePattern('^$|^[0-9]+(\.[0-9]+)?$')][string]$VrHudDistance = '',
    [ValidatePattern('^$|^[0-9]+$')][string]$VrHudSize = '',
    # N15: the status HUD faded out on a glance down at the dash (hide) or
    # kept (keep); left empty takes the saved setting (hidden by default
    # since B5, against the dash's edge where the head looks).
    [ValidateSet('','hide','keep')][string]$VrHudDash = '',
    # N20: the status HUD's layout in a headset: cockpit (the default since
    # B9; B8's: the owner's placement fixed in the cockpit, to glance at, its
    # weapons table and own Mech's card raised by -VrHudLift), pilot (since
    # B7 the owner's placement, -VrHudPlacement, following the horizon),
    # helmet, horizon, or single (N06's one plane); left empty takes the
    # saved setting.
    [ValidateSet('','pilot','helmet','horizon','cockpit','single')][string]$VrHudLayout = '',
    # B5: the side panels leaned in a layout as the desktop's are (on; since
    # B6 read for where the layout places them), as B5 read them at the
    # desktop's corners (corner), or flat facing the eye as N20 drew them
    # (off, the control). B7: owner (the default) leans the pilot layout's
    # panels as the owner's placement gives them; on is B6's, as before.
    [ValidateSet('owner','on','corner','off')][string]$VrHudLean = 'owner',
    # B7: a vr-hud-placement/1 file (the HUD placer's export) for the pilot
    # layout, over the owner's approved placement compiled in; empty keeps
    # the approved one (B8: the closer placement). B8: final names the
    # 2026-10-14 placement compiled in, the control.
    [string]$VrHudPlacement = '',
    # B8: how large the target's box, its lock and the lead marker draw in a
    # headset's eye: hud (the default, the head HUD's own scale, 0.76 of the
    # desktop's angle at 55 degrees), desktop (the desktop's angle), a number
    # (times the desktop's angle, 0.25 to 4), or eye (the eye's height over
    # 1,080 lines, as before: 2.5 times the desktop's angle on a Steam
    # Frame); empty takes the default.
    [ValidatePattern('^$|^(hud|desktop|eye|[0-9]+(\.[0-9]+)?)$')][string]$VrTargetBoxScale = '',
    # B8: a target box's floor: none (the original's, Classic's HUD) or 8
    # (this client's, the Enhanced HUD's); empty follows the HUD.
    [ValidateSet('','none','8')][string]$TargetBoxFloor = '',
    # B6: the compass's height in a headset, degrees over the reticle (pilot)
    # or the horizon (horizon, cockpit), 12 to 30; empty takes the saved
    # setting.
    [string]$VrCompassPitch = '',
    # B9: Classic's HUD in a headset, the original's on one plane ahead (at
    # -VrHudDistance and -VrHudSize): cockpit (fixed in the cockpit), horizon
    # (held to the horizon) or off (no HUD but the aim cross, as before);
    # empty takes the saved setting (fixed in the cockpit by default).
    [ValidateSet('','cockpit','horizon','off')][string]$VrClassicHud = '',
    # B9: how far the cockpit-fixed layout raises its weapons table and own
    # Mech's card, degrees (0 to 20; 0 stands them where the pilot layout
    # does, B8's); empty takes the default, 8, clear of the Catapult's
    # displays.
    [ValidatePattern('^$|^[0-9]+(\.[0-9]+)?$')][string]$VrHudLift = '',
    # N15: the opening fade-in from black, in both presets (off: full
    # colour from the first frame, Titanium's look).
    [ValidateSet('on','off')][string]$OpeningFade = 'on',
    # C5: the opening's black falls evenly over about two seconds of frame
    # time (even, the default) or at N15's recovered step count (recovered).
    [ValidateSet('even','recovered')][string]$OpeningFadePace = 'even',
    [ValidateSet('on','off')][string]$SlopeMaterials = 'on',
    # N09: map takes each material pair's own band (Luthien's), else 5,12.
    # T5: -SlopeBand is the relief ground's band (MERCS_RELIEF_STEEP) and
    # -SheetBand the archive's faces' and the authored and remade sheets'
    # (MERCS_SHEET_STEEP); before T5 the one band moved both.
    [ValidatePattern('^(map|[0-9.]+,[0-9.]+)$')][string]$SlopeBand = 'map',
    [ValidatePattern('^(map|[0-9.]+,[0-9.]+)$')][string]$SheetBand = 'map',
    # T6: the strength whose slope chooses the relief ground's material past
    # it (MERCS_RELIEF_TEXTURING; 'relief' is the ground's own slope, before
    # T6), and whether a face's steep material blends across its edges
    # (MERCS_SLOPE_SEAM; 'hard' keeps each face's own, before T6), over how
    # many metres either side of an edge (MERCS_SLOPE_SEAM_WIDTH; 25 since the
    # owner's flight of 2026-10-15, T6's was 5).
    [ValidatePattern('^(relief|[0-9]+(\.[0-9]+)?)$')][string]$ReliefTexturing = '5',
    [ValidateSet('smooth','hard')][string]$SlopeSeam = 'smooth',
    [ValidateRange(0.5,200)][double]$SlopeSeamWidth = 25,
    [ValidateRange(1,256)][double]$SlopeRepeat = 16,
    [ValidateSet('smooth','flat')][string]$SheetNormals = 'smooth',
    [ValidateSet('all','ground-review','river-review','river-cooling','shading-review','bc7-bake','tree-break-review','debris-review','tier-review')][string]$ProbeName = 'all',
    [ValidateSet('off','albedo','normal','bumped','mask','light','face','blend')][string]$ShadingDebug = 'off',
    [string]$ReviewViews = '',
    [ValidatePattern('^$|^[a-z0-9_-]+,[0-9]+,[0-9]+$')][string]$ReviewClip = '',
    # D5: lit impacts the shading review stages, 'x,y,z' or
    # 'view@ahead,across,up' (metres), ';' between (MERCS_REVIEW_IMPACTS).
    [string]$ReviewImpacts = '',
    [ValidateSet('on','off')][string]$Lights = 'on',
    # The point lights' law (ADR 0052): empty takes the preset's (the falloff
    # under Enhanced, the box under Classic); on the falloff, off the box.
    [ValidateSet('','off','on')][string]$LightFalloff = '',
    # A5: where a mis-authored hull stands (V_BFLEEF): empty takes the rule's
    # (realigned, drawn and simulated, in both presets); off is the archive's
    # placement, Titanium's, the control.
    [ValidateSet('','off','on')][string]$WorldRealign = '',
    # E5: the smoke and fire cards: empty takes the preset's (recovered, as
    # the 8-bit build draws them, under Classic; omitted under Enhanced);
    # recovered or off over it.
    [ValidateSet('','recovered','off')][string]$EffectCards = '',
    # E5: the road line, the road and the billboard, restored in both
    # presets: empty restores them; omit leaves them out as Titanium does
    # (the control); flat draws every unbound face flat, as before N02.
    [ValidateSet('','omit','flat')][string]$WorldUnbound = '',
    [ValidateSet('mesh','sheets','face')][string]$LightGate = 'mesh',
    # N12: a second shallow material blended into the SIG pair (a pilot, off
    # by default): landform (recipe 3's regions), noise, or an authored mask
    # PNG (-MaterialBlendMask); the landform, edge, variation and repeat.
    [ValidateSet('off','landform','noise','mask')][string]$MaterialBlend = 'off',
    [string]$MaterialBlendMask = '',
    [ValidateSet('hills','rolling','plains')][string]$MaterialBlendLandform = 'hills',
    [ValidateRange(0,1)][double]$MaterialBlendEdge = 0.5,
    [ValidateRange(0,1)][double]$MaterialBlendVariation = 0.2,
    [ValidateRange(1,256)][double]$MaterialBlendRepeat = 23,
    [ValidateSet('on','off')][string]$MaterialBlendTurn = 'on',
    [ValidatePattern('^$|^[A-Za-z0-9_]+$')][string]$MaterialBlendPartner = '',
    # M8: the relief ground's material by height, shape and patch, and its
    # variants per patch (MERCS_TERRAIN_*): on (each part at 1, cells of 32 m)
    # or off (the ground before M8, the control). Each part 0 (off) to 2; the
    # cells 8 to 256 m, or off; the joins' edge 0 (a cross-fade) to 1 (crisp).
    # -TerrainVarietyDebug draws the relief ground as the parts' weights (red
    # rock, green the variant, blue the cell), in one colour (a mask), or as
    # its texture samples (thirty-seconds in red). -TerrainVariantTone (P8,
    # Q14): the variant's tone, each map family's (drier for grass and soil,
    # paler for sand, snow and rock, darker for ice since P9), or darker (M8's,
    # the control), drier or paler for every family.
    [ValidateSet('on','off')][string]$TerrainVariety = 'on',
    [ValidateRange(0,2)][double]$TerrainHeight = 1,
    [ValidateRange(0,2)][double]$TerrainShape = 1,
    [ValidateRange(0,2)][double]$TerrainPatches = 1,
    [ValidatePattern('^(off|[0-9]+(\.[0-9]+)?)$')][string]$TerrainVariants = '32',
    [ValidateRange(0,2)][double]$TerrainMacro = 1,
    [ValidateRange(0,1)][double]$TerrainEdge = 0.5,
    [ValidateSet('off','weights','ground','samples','sheets')][string]$TerrainVarietyDebug = 'off',
    [ValidateSet('family','darker','drier','paler')][string]$TerrainVariantTone = 'family',
    # M9: M8's variety on the remade terrain sheets only (the owner's Q15 of
    # stage 4; MERCS_SHEET_VARIETY): on, or off (today's sheets, the control).
    # It draws where M8 does; -TerrainVarietyDebug sheets draws the sheets in
    # one colour.
    [ValidateSet('on','off')][string]$SheetVariety = 'on',
    # P9: ice's slight sheen (the owner's Q11 of stage 5; MERCS_ICE_SHEEN): its
    # strength on ice materials (SPAICE1, the space stations' floors), 0 to 2,
    # or off (the look before, the control). Nothing on snow or any other.
    [ValidatePattern('^(off|[0-9]+(\.[0-9]+)?)$')][string]$IceSheen = '1',

    [ValidateSet('on','off')][string]$VrFade = 'on',
    [ValidateSet('on','off')][string]$VrVignette = 'off',
    [ValidateSet('off','on')][string]$VrTrace = 'off',
    # The window under VR: one eye filling it, cropped to its shape about
    # where the eye looks ahead (MERCS_VR_MIRROR, for recording); '' both
    # eyes fitted side by side.
    [ValidateSet('','left','right','both')][string]$VrMirror = '',
    [ValidateRange(1,1000000)][int]$VrShot = 90,
    [ValidateRange(1,1000)][int]$VrRate = 90,
    # N08: per-pass GPU timers in the flight's own loop, read back without
    # waiting; with -VrTrace on their rows go into vr-trace.csv.
    [ValidateSet('off','parts','frame')][string]$GpuTimers = 'off',
    # N08's two corrections, each with its control: off asks the whole
    # support for the draped shadows, and lays the headset HUD out per eye.
    [ValidateSet('on','off')][string]$DrapeLocal = 'on',
    [ValidateSet('on','off')][string]$VrHudOnce = 'on',
    # N18: modern shadow maps (the Enhanced default), the original's draped
    # shadows (Classic's, and Enhanced's control), or none; 'preset' leaves
    # MERCS_SHADOWS unset so the flight's preset chooses.
    [ValidateSet('preset','modern','draped','off')][string]$Shadows = 'preset',
    # N19: frames between the far cascade's redraws (MERCS_SHADOW_REFRESH);
    # empty leaves the client's default (2, the owner's Q74).
    [ValidateSet('','1','2','3','4')][string]$ShadowRefresh = '',
    # G7: the cockpit interior's sun dark in the world's shadow (world, the
    # client's default) or its own sun tiles alone (off); the props' cheap
    # casters in the far cascades (on, the default) or none (off). Empty
    # leaves the client's default.
    [ValidateSet('','world','off')][string]$CockpitShadow = '',
    [ValidateSet('','on','off')][string]$ShadowFar = '',
    [switch]$Compare,
    [switch]$DryRun
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($Mode -eq 'Probe') { $Mech='authored' } # Existing probe dispatch uses the authored roster.
if ($Vr -ne 'off' -and $Mode -ne 'Flight') { throw 'VR uses -Mode Flight; self-tests do not enter the runtime frame loop.' }
function Absolute([string]$Path) {
    if ($Path -notmatch '^(?:[A-Za-z]:[\\/]|\\\\|//)') {
        throw "An absolute path is required: $Path"
    }
    if ($Path -match '^[Xx]:') { throw 'Use the UNC share path or an explicitly selected local cache, not X:.' }
    [IO.Path]::GetFullPath($Path)
}
$Client = Absolute $Client
$Archive = Absolute $Archive
$MechRoot = Absolute $MechRoot
$Output = Absolute $Output
if ($DressingCache) { $DressingCache = Absolute $DressingCache }
if ($ShippedTextures -and $ShippedTextures -ne 'off') { $ShippedTextures = Absolute $ShippedTextures }
if ($BakeOut) { $BakeOut = Absolute $BakeOut }
if ($ProbeName -eq 'bc7-bake' -and !$BakeOut) { throw '-ProbeName bc7-bake needs -BakeOut <folder>' }
if ($RecordFlights) { $RecordFlights = Absolute $RecordFlights }
if ($VrHudPlacement -and $VrHudPlacement -notin @('final','closer')) {
    $VrHudPlacement = Absolute $VrHudPlacement
    if (!(Test-Path -LiteralPath $VrHudPlacement -PathType Leaf)) { throw "Missing -VrHudPlacement file: $VrHudPlacement" }
}
# Keep explicitly supplied flight roots authoritative. A standalone review
# uses the installed pack order when present, otherwise the matching share.
if (-not $PSBoundParameters.ContainsKey('WorldRoots')) {
    $installed = Join-Path (Split-Path -Parent $Client) 'world-packages'
    if (Test-Path -LiteralPath $installed -PathType Container) {
        $WorldRoots = @(Get-ChildItem -LiteralPath $installed -Directory |
            Where-Object { $_.Name -match '^\d\d-' } | Sort-Object Name |
            ForEach-Object { $_.FullName })
        if (!$WorldRoots.Count) { $WorldRoots = @($installed) }
    } else {
        $world = [IO.Path]::GetFullPath((Join-Path $WorldRoots[0] '..\..\..'))
        if ($Scene -match '^wol[1-5]scn1$') {
            $WorldRoots += Join-Path $world 'world-remake\wol-anew\lods-5\packages'
        } elseif ($Scene -match '^lut[125]scn1$') {
            $WorldRoots += Join-Path $world 'world-remake\lut-anew\lods-6b\packages'
        } elseif ($Scene -match '^mcc[47]scn1$') {
            $WorldRoots += Join-Path $world 'l12\lods-sig2-20261021\packages'
        }
    }
}
$WorldRoots = @($WorldRoots | ForEach-Object { Absolute $_ })
foreach ($file in @($Client,$Archive)) {
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing file: $file" }
}
foreach ($name in @('model.glb','remake.json','albedo.png','normal.png','orm.png','paint_mask.png','camo.png','number.png','insignia.png','cockpit.glb','cockpit.json')) {
    $file = Join-Path $MechRoot "catapult/$name"
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing requested Catapult asset: $file" }
}
# Preserve the explicit loader selection before the clean MERCS environment is
# built. The loader finds the active OpenXR runtime; this does not select one.
if ($Vr -eq 'on') {
    $steamRoots=@()
    $steamPath=Get-ItemPropertyValue -LiteralPath 'HKCU:\Software\Valve\Steam' -Name SteamPath -ErrorAction SilentlyContinue
    if ($steamPath) { $steamRoots += $steamPath }
    if (${env:ProgramFiles(x86)}) { $steamRoots += Join-Path ${env:ProgramFiles(x86)} 'Steam' }
    foreach ($steamRoot in @($steamRoots)) {
        $libraries=[IO.Path]::Combine($steamRoot, 'steamapps/libraryfolders.vdf')
        if (Test-Path -LiteralPath $libraries -PathType Leaf) {
            foreach ($match in [regex]::Matches([IO.File]::ReadAllText($libraries), '"path"\s+"([^"]+)"')) {
                $steamRoots += $match.Groups[1].Value.Replace('\\','\')
            }
        }
    }
    if (!$OpenXrLoader -and $env:MERCS_OPENXR_LOADER) { $OpenXrLoader=$env:MERCS_OPENXR_LOADER }
    if (!$OpenXrLoader) {
        $loaderCandidates=@((Join-Path (Split-Path -Parent $Client) 'openxr_loader.dll'))
        foreach ($steamRoot in @($steamRoots | Select-Object -Unique)) {
            $loaderCandidates += [IO.Path]::Combine($steamRoot, 'steamapps/common/SteamVR/bin/win64/openxr_loader.dll')
        }
        foreach ($directory in ($env:PATH -split ';')) {
            if ($directory.Trim()) { $loaderCandidates += [IO.Path]::Combine($directory.Trim().Trim('"'), 'openxr_loader.dll') }
        }
        $OpenXrLoader=$loaderCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf -ErrorAction SilentlyContinue } | Select-Object -First 1
    }
    if (!$OpenXrLoader) { throw 'OpenXR loader not found. Set MERCS_OPENXR_LOADER to the absolute path of the 64-bit openxr_loader.dll and retry.' }
    $OpenXrLoader=Absolute $OpenXrLoader
    if (!(Test-Path -LiteralPath $OpenXrLoader -PathType Leaf)) { throw "OpenXR loader not found: $OpenXrLoader" }
    Write-Host "VR: OpenXR loader $OpenXrLoader"
    if ($OpenXrRuntime -eq 'steamvr') {
        $runtimeCandidates=@($steamRoots | Select-Object -Unique | ForEach-Object { [IO.Path]::Combine($_, 'steamapps/common/SteamVR/steamxr_win64.json') })
        $OpenXrRuntime=$runtimeCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf -ErrorAction SilentlyContinue } | Select-Object -First 1
        if (!$OpenXrRuntime) { throw 'SteamVR OpenXR runtime manifest not found in the installed Steam libraries.' }
    }
    if ($OpenXrRuntime) {
        $OpenXrRuntime=Absolute $OpenXrRuntime
        if (!(Test-Path -LiteralPath $OpenXrRuntime -PathType Leaf)) { throw "OpenXR runtime manifest not found: $OpenXrRuntime" }
        Write-Host "VR: OpenXR runtime $OpenXrRuntime (this launch)"
    }
}
$parameterPath=Join-Path (Split-Path -Parent $Archive) 'SKYGND.PAR'
$missionKey=$Scene.Substring(0,[Math]::Min(4,$Scene.Length)).ToLowerInvariant()
$lightProvenance=[ordered]@{ requested=$SceneLights; path=$parameterPath; missionKey=$missionKey; recordFound=$false; status='compiled-fallback'; amb=$null; wa=$null; wb=$null }
if(Test-Path -LiteralPath $parameterPath -PathType Leaf) {
    $parameters=[IO.File]::ReadAllText($parameterPath)
    $record=[regex]::Match($parameters, '(?im)^\s*mission='+[regex]::Escape($missionKey)+'\b[^\r\n]*')
    $lightProvenance.recordFound=$record.Success
    if($record.Success) {
        foreach($key in @('amb','wa','wb')) {
            $field=[regex]::Match($record.Value, '(?:^|\s)'+$key+'=([^\s]+)')
            if($field.Success) { $lightProvenance[$key]=$field.Groups[1].Value }
        }
        if($lightProvenance.amb -and $lightProvenance.wa -and $lightProvenance.wb) { $lightProvenance.status='authored-record; applied values in runtime log' }
    }
}
if($SceneLights -eq 'legacy') { $lightProvenance.status='legacy stand-in requested' }
elseif($lightProvenance.status -eq 'compiled-fallback') { Write-Warning "No complete authored lights for $missionKey in $parameterPath; the compiled fallback will be reviewed." }
$packages = @()
if ($Assets -eq 'remade' -or $Compare) {
    foreach ($root in $WorldRoots) {
        if (!(Test-Path -LiteralPath $root -PathType Container)) { throw "Missing requested world root: $root" }
        $dirs = @(Get-Item -LiteralPath $root) + @(Get-ChildItem -LiteralPath $root -Directory)
        $found = @($dirs | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'model.glb') -PathType Leaf })
        if (!$found.Count) { throw "No model.glb packages under $root" }
        foreach ($dir in $found) {
            if (!(Test-Path -LiteralPath (Join-Path $dir.FullName 'remake.json'))) { throw "Missing remake.json: $dir" }
            $packages += $dir.FullName
        }
    }
}
if (Test-Path -LiteralPath $Output) { throw "Choose a NEW output directory: $Output" }
$variants = @($Assets)
if ($Compare) { $variants = @('original','remade') }
foreach ($variant in $variants) {
    $destination = Join-Path $Output $variant
    # B13 (the owner's Q13 of stage 8): MERCS_MECHS is left unset. Enhanced's
    # column draws the remade Mechs wherever a chassis has a package (under
    # -MechRoot) and the archive's elsewhere, as a player without the
    # launcher flies them; the Classic block sets 'archive', and -Levers @{
    # MERCS_MECHS='remade' } or 'archive' sets either over a preset.
    $envs = [ordered]@{
        MERCS_PRJ=$Archive; MERCS_REMAKE=$MechRoot
        MERCS_WORLD_ASSETS=$variant; MERCS_WORLD_ASSETS_DIR=($WorldRoots -join ';')
        MERCS_WORLD_SHEET_LOD=$SheetLod; MERCS_WORLD_ASSETS_SHEETS='relief'; MERCS_TEXTURES=$Textures; MERCS_TEXTURES_ACTORS='off'
        MERCS_TEXTURES_SIZE=$TextureSize; MERCS_TEXTURES_BUDGET='3072'; MERCS_TEXTURES_WAIT='1'
        MERCS_DRESSING=$Dressing; MERCS_RELIEF=$Relief; MERCS_RELIEF_RECIPE=$ReliefRecipe
        MERCS_DRESSING_WAIT='1'; MERCS_DRESSING_BUDGET='2000000'
        MERCS_DRESSING_GRASS_GRASSLAND=[string]$GrasslandMultiplier
        MERCS_DRESSING_GRASS_DESERT='1'; MERCS_DRESSING_GRASS_BURNT_FOREST='1'
        MERCS_DRESSING_TRANSITIONS=$PropTransitions; MERCS_DRESSING_SCALE=$PropScale; MERCS_DRESSING_SNAGS=$PropSnags
        MERCS_WORLD_RENDERER=$Renderer; MERCS_TEXTURE_MIPS=$Mips; MERCS_LIGHT_SPACE=$Light
        MERCS_SCENE_LIGHTS=$SceneLights; MERCS_LIGHT_EXPOSURE='0'; MERCS_EMISSION='on'; MERCS_EMISSION_FOG='fogged'
        MERCS_FOG_TUNING=$FogTuning; MERCS_FOG_CURVE=$FogCurve; MERCS_FOG_FAR=$FogFar; MERCS_WINDOWS=$WindowMaterials
        MERCS_WINDOW_TINTS=$WindowTints
        MERCS_RESOLUTION=$Resolution; MERCS_RENDER_OUT=$destination
        MERCS_LOG=(Join-Path $destination 'client.log'); MERCS_SELFTEST_EXPLOSION='0,0,-100000'
        MERCS_SELFTEST_LOCK='scanned'; MERCS_SELFTEST_DAMAGE='1'
        MERCS_TEXTURE_FILTER=$Filter; MERCS_EIGHT_BIT='off'; MERCS_WORLD_FAN='faces'
        MERCS_ENHANCED_HUD='1'; MERCS_VIEW_PITCH='centred'; MERCS_VR=$Vr
        MERCS_VR_FADE=$VrFade; MERCS_VR_VIGNETTE=$VrVignette
        MERCS_VR_HEAD=$VrHead; MERCS_VR_EYE=$VrEye
        MERCS_VR_HUD=$VrHud; MERCS_VR_SHOT=[string]$VrShot; MERCS_VR_GLANCE='replace'
        MERCS_VR_HUD_ANCHOR=$VrHudAnchor
        MERCS_VR_BOB='cockpit'; MERCS_VR_JOLT='cockpit'; MERCS_VR_LEAN='clamp'
        MERCS_COCKPIT_MODE='active'
        MERCS_RELIEF_GROUND='on'; MERCS_RELIEF_STEEP=$SlopeBand; MERCS_SHEET_STEEP=$SheetBand
        MERCS_RELIEF_TEXTURING=$ReliefTexturing; MERCS_SLOPE_SEAM=$SlopeSeam
        MERCS_SLOPE_SEAM_WIDTH=$SlopeSeamWidth.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_SLOPE_MATERIALS=$SlopeMaterials; MERCS_SLOPE_REPEAT=$SlopeRepeat.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_SHEET_NORMALS=$SheetNormals
        MERCS_SHADING_DEBUG=$ShadingDebug
        MERCS_LIGHTS=$Lights
        MERCS_LIGHT_GATE=$LightGate
        MERCS_GPU_TIMERS=$GpuTimers
        MERCS_DRAPE_LOCAL=$DrapeLocal; MERCS_VR_HUD_ONCE=$VrHudOnce
        MERCS_OPENING_FADE=$OpeningFade; MERCS_OPENING_FADE_PACE=$OpeningFadePace
        MERCS_MATERIAL_BLEND=$MaterialBlend; MERCS_MATERIAL_BLEND_LANDFORM=$MaterialBlendLandform
        MERCS_MATERIAL_BLEND_EDGE=$MaterialBlendEdge.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_MATERIAL_BLEND_VARIATION=$MaterialBlendVariation.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_MATERIAL_BLEND_REPEAT=$MaterialBlendRepeat.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_MATERIAL_BLEND_TURN=$MaterialBlendTurn
        MERCS_TERRAIN_VARIETY=$TerrainVariety
        MERCS_TERRAIN_HEIGHT_MATERIALS=$TerrainHeight.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_TERRAIN_SHAPE_MATERIALS=$TerrainShape.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_TERRAIN_PATCHES=$TerrainPatches.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_TERRAIN_VARIANTS=$TerrainVariants
        MERCS_TERRAIN_MACRO=$TerrainMacro.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_TERRAIN_EDGE=$TerrainEdge.ToString([Globalization.CultureInfo]::InvariantCulture)
        MERCS_TERRAIN_VARIETY_DEBUG=$TerrainVarietyDebug
        MERCS_TERRAIN_VARIANT_TONE=$TerrainVariantTone
        MERCS_SHEET_VARIETY=$SheetVariety
        MERCS_ICE_SHEEN=$IceSheen
    }
    if ($MaterialBlendPartner) { $envs.MERCS_MATERIAL_BLEND_PARTNER=$MaterialBlendPartner }
    if ($MaterialBlend -eq 'mask') {
        if (!$MaterialBlendMask -or !(Test-Path -LiteralPath $MaterialBlendMask -PathType Leaf)) { throw "-MaterialBlend mask needs an existing -MaterialBlendMask PNG" }
        $envs.MERCS_MATERIAL_BLEND_MASK=(Absolute $MaterialBlendMask)
    }
    if ($Shadows -ne 'preset') { $envs.MERCS_SHADOWS=$Shadows }
    if ($ShadowRefresh) { $envs.MERCS_SHADOW_REFRESH=$ShadowRefresh }
    if ($CockpitShadow) { $envs.MERCS_COCKPIT_SHADOW=$CockpitShadow }
    if ($ShadowFar) { $envs.MERCS_SHADOW_FAR=$ShadowFar }
    if ($LightFalloff) { $envs.MERCS_LIGHT_FALLOFF=$LightFalloff }
    if ($WorldRealign) { $envs.MERCS_WORLD_REALIGN=$WorldRealign }
    if ($WorldUnbound) { $envs.MERCS_WORLD_UNBOUND=$WorldUnbound }
    if ($ReviewViews) { $envs.MERCS_REVIEW_VIEWS=$ReviewViews }
    if ($ReviewClip) { $envs.MERCS_REVIEW_CLIP=$ReviewClip }
    if ($ReviewImpacts) { $envs.MERCS_REVIEW_IMPACTS=$ReviewImpacts }
    if ($Vr -eq 'on') { $envs.MERCS_OPENXR_LOADER=$OpenXrLoader }
    if ($Vr -eq 'on' -and $OpenXrRuntime) { $envs.XR_RUNTIME_JSON=$OpenXrRuntime }
    if ($Vr -eq 'stand-in' -or $PSBoundParameters.ContainsKey('VrSeconds')) { $envs.MERCS_VR_SECONDS=[string]$VrSeconds }
    # N07: one CSV row a VR frame (pacing, raw views, each stage of their placing).
    if ($Vr -ne 'off' -and $VrTrace -eq 'on') { $envs.MERCS_VR_TRACE=(Join-Path $destination 'vr-trace.csv') }
    if ($Vr -ne 'off' -and $VrMirror) { $envs.MERCS_VR_MIRROR=$VrMirror }
    if ($Vr -eq 'stand-in') { $envs.MERCS_VR_RATE=[string]$VrRate }
    if ($VrHudDistance) { $envs.MERCS_VR_HUD_DISTANCE=$VrHudDistance }
    if ($VrHudSize) { $envs.MERCS_VR_HUD_SIZE=$VrHudSize }
    if ($VrHudDash) { $envs.MERCS_VR_HUD_DASH=$VrHudDash }
    if ($VrHudLayout) { $envs.MERCS_VR_HUD_LAYOUT=$VrHudLayout }
    if ($Vr -ne 'off') { $envs.MERCS_VR_HUD_LEAN=$VrHudLean }
    if ($VrCompassPitch) { $envs.MERCS_VR_COMPASS_PITCH=$VrCompassPitch }
    if ($Vr -ne 'off' -and $VrHudPlacement) { $envs.MERCS_VR_HUD_PLACEMENT=$VrHudPlacement }
    if ($Vr -ne 'off' -and $VrTargetBoxScale) { $envs.MERCS_VR_TARGET_BOX_SCALE=$VrTargetBoxScale }
    if ($TargetBoxFloor) { $envs.MERCS_TARGET_BOX_FLOOR=$TargetBoxFloor }
    if ($GrassBudget -gt 0) { $envs.MERCS_DRESSING_GRASS_BUDGET=[string]$GrassBudget }
    if ($Vr -ne 'off' -and $VrClassicHud) { $envs.MERCS_VR_CLASSIC_HUD=$VrClassicHud }
    if ($Vr -ne 'off' -and $VrHudLift) { $envs.MERCS_VR_HUD_LIFT=$VrHudLift }
    if ($DressingCache) { $envs.MERCS_DRESSING_CACHE=$DressingCache }
    if ($ShippedTextures) { $envs.MERCS_TEXTURE_COMPRESSION_SHIPPED=$ShippedTextures }
    if ($BakeOut) { $envs.MERCS_BC7_BAKE_OUT=$BakeOut }
    if ($RecordFlights) { $envs.MERCS_RECORD_FLIGHTS=$RecordFlights }
    if ($FogDistance) { $envs.MERCS_FOG_DISTANCE=$FogDistance }
    # Classic: exactly Presentation::CLASSIC and Rules::CLASSIC over the
    # flight's default (Enhanced) career, nothing more (K6). Since 2026-10-14
    # Classic takes the linear filter, the graded damage shade and the sorted
    # effect depth (the owner's corrections), so the filter, the mips and the
    # light space are the launch's own (-Filter, -Mips, -Light), as a machine's
    # Graphics settings are; Classic's look keeps the archive's images, the
    # original sky and its fog whatever the filter. MERCS_LOCK_SIGHT is left
    # unset: the lock's sight line takes the rules' column (the owner's Q14
    # gives Classic the sight line too). MERCS_AUDIO_PAN is left unset too:
    # the soft pan is Classic's column as well (the owner's Q19 of stage 6, V11).
    # MERCS_DIFFICULTY is left unset too: MEDIUM is both columns' level (D6),
    # and -Levers @{ MERCS_DIFFICULTY='easy' } (or 'hard', 'none') sets it.
    # MERCS_DEATH_CARD is left unset too: the death explosion's card faces
    # the eye in Classic's column as well since round nine (the owner,
    # 2026-11-06, ADR 0039); -Levers @{ MERCS_DEATH_CARD='classic' } gives
    # the original's fixed card back.
    if ($Preset -eq 'Classic') {
        $envs.MERCS_EIGHT_BIT='on'
        $envs.MERCS_WORLD_FAN='original'; $envs.MERCS_ENHANCED_HUD='0'; $envs.MERCS_VIEW_PITCH='level'
        $envs.MERCS_DURABILITY='1'
        $envs.MERCS_SOUNDTRACK='originals'; $envs.MERCS_MUSIC_LOOP='disc'
        if ($OriginalMusic -and (Test-Path -LiteralPath $OriginalMusic -PathType Container)) { $envs.MERCS_ORIGINAL_MUSIC=$OriginalMusic }
        elseif ($OriginalMusic) { Write-Warning "No -OriginalMusic folder at $OriginalMusic; Classic plays the remade set." }
        if (!$LightFalloff) { $envs.MERCS_LIGHT_FALLOFF='off' }
        if (!$EffectCards) { $envs.MERCS_WORLD_EFFECT_CARDS='recovered' }
        if (!$Sky) { $envs.MERCS_SKY='original' }
        if (!$Falls) { $envs.MERCS_FALLS='recovered' }
        # The flat floor at Classic's strength, Classic's column (round
        # eleven; 'off' kept Enhanced's 20 under it, inert but Custom).
        if (!$Relief) { $envs.MERCS_RELIEF='classic' }
        # The 8-bit build's rotor blur, Classic's column (V11).
        $envs.MERCS_ROTOR='flipbook'
        # The original's walk cycle, Classic's column (RULE 83, ADR 0109):
        # without it the block flew the default career's planted walk (the
        # owner, round nine: "lets fix that"); -Levers @{ MERCS_MECH_GAIT='planted' }
        # plants the feet under Classic for a comparison.
        $envs.MERCS_MECH_GAIT='classic'
        # B12, the owner's note 4 of stage 7: the archive's Mechs and with
        # them the archive's cockpit (the remade interior follows the remade
        # Mech); -Levers @{ MERCS_MECHS='remade' } draws the remade for a
        # comparison. And note 3, Enhanced only: the original's light
        # amplification over the whole picture, not through the glass alone.
        $envs.MERCS_MECHS='archive'
        $envs.MERCS_THERMAL='whole'
        # Round eleven (the owner: "it's blocking mechs on rooftops in
        # classic"): every rules column Classic's differs in, the city
        # roofs' bare (RULE 82, ADR 0108) first. Without them the block flew
        # Enhanced's raised tiers solid and undrawn, its retimed weapons, its
        # walk-off push, its missiles' let-go and bet2's tank as Enhanced
        # tunes it, and the client's log said "the flight is Custom".
        # preset_restart's test resolves this block to Classic's rules and
        # presentation, and names the column a later RULE leaves out.
        # Not AI_LEAD (RULE 127) nor LANDING (RULE 128): Classic's column is
        # Enhanced's there now, and their word 'classic' keeps its old
        # meaning (the 16-bit tilt, the hover), so it would fly Custom.
        # Not OBJECTIVE_REPAIRS (RULE 144): gra5's protect is closed in
        # Classic's column too.
        foreach ($key in @('ROOF_TIERS','WEAPON_PACE','WALKOFF_PUSH','MISSILE_LET_GO','MISSILE_LEAD','SPLASH_CROWD','SHOT_GROUND','ACTOR_GROUND','ACTOR_REST','MISSILE_AGILITY','AMS','PATH_GROUND','CRAFT_ROUTES','GROUP_KEYS','OPEN_PROBE','MG_ROUNDS','HOVER_STRAFE','CRAFT_SPACING','MASC','HIRED_CONDUCT','CRAFT_ARRIVALS','ENGINE_LOSS','WAY_OUT','WAKE_TOGETHER','QUICK_START','RANGE_FALLOFF','LONG_FIRE','LEAD_RISE','TANK_DRIVE','TANK_ARMOUR','LEG_LOSS','ARMOUR_FACING','CONVERGENCE','AI_LINE_OF_FIRE','AI_WRECKS','FLYERS','RETICLE','MISSILE_LOCK','FADES','CORNER_MARKS','DISABLE_ON_LEG','MISSILE_AIM','RELIEF_AI','AI_PROBE','AI_STEERING')) {
            $envs["MERCS_$key"]='classic'
        }
    }
    if ($EffectCards) { $envs.MERCS_WORLD_EFFECT_CARDS=$EffectCards }
    if ($Falls) { $envs.MERCS_FALLS=$Falls }
    if ($Lightning) { $envs.MERCS_LIGHTNING=$Lightning }
    if ($LightningAt) { $envs.MERCS_LIGHTNING_AT=$LightningAt }
    if ($Sky) { $envs.MERCS_SKY=$Sky }
    if ($MissileAim) { $envs.MERCS_MISSILE_AIM=$MissileAim }
    if ($DisableOnLeg) { $envs.MERCS_DISABLE_ON_LEG=$DisableOnLeg }
    if ($ReliefAi) { $envs.MERCS_RELIEF_AI=$ReliefAi }
    if ($ReliefFeatures) { $envs.MERCS_RELIEF_FEATURES=$ReliefFeatures }
    if ($ReliefCliffs) { $envs.MERCS_RELIEF_CLIFFS=$ReliefCliffs }
    # -Quality: the level's rows are the client's to set (ADR 0189).
    if ($Quality) {
        foreach ($row in @('MERCS_TEXTURES','MERCS_TERRAIN_VARIETY','MERCS_SLOPE_MATERIALS','MERCS_WINDOWS')) { $envs.Remove($row) }
        # The textures' size is a row of the page as well (ADR 0191).
        if (!$PSBoundParameters.ContainsKey('TextureSize')) { $envs.Remove('MERCS_TEXTURES_SIZE') }
        # 'page' names no level: the Graphics page's rows stand.
        if ($Quality -ne 'page') { $envs.MERCS_QUALITY=$Quality }
    }
    foreach ($key in @($Levers.Keys)) {
        if ([string]$key -notmatch '^MERCS_[A-Z0-9_]+$') { throw "-Levers takes MERCS_ names only: $key" }
        $envs[[string]$key]=[string]$Levers[$key]
    }
    # Collect even a single Flight argument as an array. A scalar string's +=
    # would concatenate the scene and --mech instead of adding argv entries.
    [string[]]$arguments = @(switch ($Mode) {
        SelfTest { @('--selftest',$Scene) }
        Probe { @('--probe',$ProbeName,$Scene) }
        Flight { @($Scene) }
    })
    if ($Mech -eq 'catapult' -and $Mode -ne 'Probe') { $arguments += @('--mech','catapult') }
    if ($Mech -eq 'narc' -and $Mode -ne 'Probe') { $arguments += @('--mech','stk01std') }
    if ($Mech -eq 'commando' -and $Mode -ne 'Probe') { $arguments += @('--mech','commando') }
    if ($Mech -eq 'timbrwlf' -and $Mode -ne 'Probe') { $arguments += @('--mech','timbrwlf') }
    if ($Mech -eq 'isjenner' -and $Mode -ne 'Probe') { $arguments += @('--mech','isjenner') }
    if ($Mech -eq 'archive' -and $Mode -ne 'Probe') {
        if (!$MechConfig) { throw '-Mech archive needs -MechConfig <configuration> (fla00std, the Flashman; the client''s --mechs lists them)' }
        $arguments += @('--mech',$MechConfig)
    }
    # -MechConfig names the configuration --mech flies.
    if ($MechConfig -and $Mode -ne 'Probe') {
        $at = [array]::IndexOf($arguments, '--mech')
        if ($at -lt 0) { throw "-MechConfig $MechConfig needs a -Mech that names a chassis (not $Mech)" }
        $arguments[$at + 1] = $MechConfig
    }
    # B13: the remade Mechs unless a lever or the Classic block says the
    # archive's (unset is Enhanced's column, the remade).
    $remadeMechs = $envs['MERCS_MECHS'] -notin @('archive','classic')
    $manifest = [ordered]@{ client=$Client; arguments=$arguments; preset=$Preset; sceneLights=$lightProvenance; environment=$envs; expectedPackages=$packages; requestedMech=$Mech; expectedMech=$(if ($Mech -eq 'catapult' -and $remadeMechs) { Join-Path $MechRoot 'catapult' } elseif ($Mech -eq 'catapult') { 'cat00std, the archive Catapult and its cockpit (MERCS_MECHS=archive)' } elseif ($Mech -eq 'narc') { 'stk01std, the archive Stalker STK-5M with a NARC and LRMs; archive model' } elseif ($Mech -eq 'commando') { Join-Path $MechRoot 'commando' } elseif ($Mech -eq 'timbrwlf') { Join-Path $MechRoot 'timbrwlf' } elseif ($Mech -eq 'isjenner') { Join-Path $MechRoot 'isjenner' } elseif ($Mech -eq 'archive') { "$MechConfig, an archive configuration; its archive model unless a remade package covers its chassis" } else { 'authored mission roster; archive model fallback is expected' }); timeoutSeconds=$TimeoutSeconds }
    $json = $manifest | ConvertTo-Json -Depth 5
    if ($DryRun) { $json; continue }
    New-Item -ItemType Directory -Path $destination -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $destination 'launch.json'),$json)
    if ($PruneTextureCaches) {
        $steps = New-Object Collections.ArrayList
        [void]$steps.Add(@('prune-dryrun',"--prune-texture-caches $PruneTextureCaches"))
        if ($PruneRemove) { [void]$steps.Add(@('prune-remove',"--prune-texture-caches $PruneTextureCaches --remove")) }
        foreach ($step in $steps) {
            $prune = New-Object Diagnostics.ProcessStartInfo
            $prune.FileName=$Client; $prune.Arguments=$step[1]; $prune.WorkingDirectory=Split-Path -Parent $Client
            $prune.UseShellExecute=$false; $prune.CreateNoWindow=$true; $prune.RedirectStandardOutput=$true; $prune.RedirectStandardError=$true
            foreach ($key in @($prune.EnvironmentVariables.Keys)) { if ($key -like 'MERCS_*') { $prune.EnvironmentVariables.Remove($key) } }
            foreach ($entry in $envs.GetEnumerator()) { $prune.EnvironmentVariables[$entry.Key]=[string]$entry.Value }
            $pruned = [Diagnostics.Process]::Start($prune)
            $pruneOut=$pruned.StandardOutput.ReadToEndAsync(); $pruneErr=$pruned.StandardError.ReadToEndAsync()
            if (!$pruned.WaitForExit($TimeoutSeconds*1000)) { $pruned.Kill(); $pruned.WaitForExit(); throw "The texture caches' $($step[0]) timed out; see $destination" }
            $pruneLog=$pruneOut.GetAwaiter().GetResult()+$pruneErr.GetAwaiter().GetResult()
            [IO.File]::WriteAllText((Join-Path $destination "$($step[0]).log"),$pruneLog)
            ($pruneLog -split "`r?`n") | Where-Object { $_ -like 'texture caches:*' } | ForEach-Object { Write-Output $_ }
            if ($pruned.ExitCode -ne 0) { throw "The texture caches' $($step[0]) failed; see $destination\$($step[0]).log" }
        }
        if (!$PruneRemove) { Write-Output "A dry run: nothing removed. The listing is $destination\prune-dryrun.log; add -PruneRemove to remove it." }
        continue
    }
    if ($PrepareTextures -and $Textures -eq 'remade') {
        $prep = New-Object Diagnostics.ProcessStartInfo
        $prep.FileName=$Client; $prep.Arguments='--prepare-textures'; $prep.WorkingDirectory=Split-Path -Parent $Client
        $prep.UseShellExecute=$false; $prep.CreateNoWindow=$true; $prep.RedirectStandardOutput=$true; $prep.RedirectStandardError=$true
        foreach ($key in @($prep.EnvironmentVariables.Keys)) { if ($key -like 'MERCS_*') { $prep.EnvironmentVariables.Remove($key) } }
        foreach ($entry in $envs.GetEnumerator()) { $prep.EnvironmentVariables[$entry.Key]=[string]$entry.Value }
        $prep.EnvironmentVariables['MERCS_LOG']=(Join-Path $destination 'prepare-textures-client.log')
        $prepared = [Diagnostics.Process]::Start($prep)
        $prepOut=$prepared.StandardOutput.ReadToEndAsync(); $prepErr=$prepared.StandardError.ReadToEndAsync()
        if (!$prepared.WaitForExit($TimeoutSeconds*1000)) { $prepared.Kill(); $prepared.WaitForExit(); throw "The traced textures' build timed out; see $destination" }
        [IO.File]::WriteAllText((Join-Path $destination 'prepare-textures.log'),$prepOut.GetAwaiter().GetResult()+$prepErr.GetAwaiter().GetResult())
        if ($prepared.ExitCode -ne 0) { throw "The traced textures' build failed; see $destination\prepare-textures.log" }
    }
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName=$Client; $info.Arguments=($arguments -join ' ')
    $info.WorkingDirectory=Split-Path -Parent $Client
    $info.UseShellExecute=$false; $info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$true; $info.RedirectStandardError=$true
    foreach ($key in @($info.EnvironmentVariables.Keys)) {
        if ($key -like 'MERCS_*') { $info.EnvironmentVariables.Remove($key) }
    }
    foreach ($entry in $envs.GetEnumerator()) { $info.EnvironmentVariables[$entry.Key]=[string]$entry.Value }
    $process = New-Object Diagnostics.Process
    $process.StartInfo=$info
    $started = $false
    try {
        if (!$process.Start()) { throw 'Client did not start' }
        $started = $true
        $stdout=$process.StandardOutput.ReadToEndAsync(); $stderr=$process.StandardError.ReadToEndAsync()
        $timedOut = !$process.WaitForExit($TimeoutSeconds*1000)
        if ($timedOut) { $process.Kill(); $process.WaitForExit() }
        $out=$stdout.GetAwaiter().GetResult(); $err=$stderr.GetAwaiter().GetResult()
        [IO.File]::WriteAllText((Join-Path $destination 'stdout.log'),$out)
        [IO.File]::WriteAllText((Join-Path $destination 'stderr.log'),$err)
        $log=$out+"`n"+$err
        if (Test-Path -LiteralPath $envs.MERCS_LOG) { $log += [IO.File]::ReadAllText($envs.MERCS_LOG) }
        if ($timedOut) { throw "Client timed out after $TimeoutSeconds seconds; logs saved in $destination" }
        if ($process.ExitCode -ne 0) { throw "Client exited $($process.ExitCode); see $destination" }
        if ($log -match 'reported an error|failed while drawing|VR panel pipeline|panicked at|world pipeline was refused|Shader .* parsing error') { throw "Renderer/runtime error; see $destination" }
        if ($log -match 'no scene in the archive assembled into a runnable mission') { throw "Mission did not load; check the arguments in launch.json and the client logs: $destination" }
        if ($Vr -eq 'on') {
            $vrFailure=[regex]::Match($log, '(?m)^vr: stopped at stage [^\r\n]+')
            if ($vrFailure.Success) { throw "OpenXR startup failed: $($vrFailure.Value); see $destination" }
        }
        if ($SceneLights -eq 'authored' -and $log -notmatch ('scene lights: '+[regex]::Escape($Scene)+': Some\(SceneLight')) {
            throw "Authored lighting application not confirmed; use -SceneLights legacy for a pre-L1 control: $destination"
        }
        if ($Mode -ne 'Probe' -and $Mech -eq 'catapult' -and $remadeMechs -and $log -notmatch 'catapult drawn from its package') { throw "Catapult did not load its requested package; see $destination" }
        # B12: Classic flies the archive's Catapult (MERCS_MECHS=archive).
        if ($Mode -ne 'Probe' -and $Mech -eq 'catapult' -and !$remadeMechs) {
            if ($log -notmatch 'flying .*\(cat[0-9a-z]+ on catapult\)') { throw "The archive Catapult was not confirmed; see $destination" }
            if ($log -match 'catapult drawn from its package') { Write-Warning "MERCS_MECHS=$($envs['MERCS_MECHS']) but the Catapult was drawn from its package; see $destination" }
        }
        if ($Mode -ne 'Probe' -and $Mech -eq 'authored' -and $Scene -eq 'sig2scn1' -and $log -notmatch 'player Mech pegasus from configuration peg00std') { throw 'Authored SIG2 Pegasus roster was not confirmed.' }
        if ($Mode -ne 'Probe' -and $Mech -eq 'narc' -and $log -notmatch 'flying .*\(stk01std on ') { throw "The NARC Stalker (stk01std) was not confirmed; see $destination" }
        if ($Mode -ne 'Probe' -and $Mech -eq 'commando' -and $remadeMechs -and $log -notmatch "commando's cockpit drawn from its package") { throw "The Commando did not load its cockpit; see $destination" }
        if ($Mode -ne 'Probe' -and $MechConfig -and $log -notmatch "flying .*\($MechConfig on ") { throw "The configuration $MechConfig was not confirmed; see $destination" }
        if ($variant -eq 'remade' -and $Mode -ne 'Probe') {
            if ($log -match 'WARNING: no remade blocks|WARNING: remade assets requested|WARNING: cannot read package root') { throw "Requested world assets failed to load; see $destination" }
            if ($log -notmatch 'world assets: [1-9][0-9]* drawn blocks remade') { throw "No remade world blocks confirmed; see $destination" }
            $reliefOn = if ($Relief) { $Relief -ne 'off' } else { $Preset -ne 'Classic' }
            if ($Scene -eq 'sig2scn1' -and $reliefOn -and $log -notmatch '(?m)world assets: TL1SIG[A-Z]+: [1-9][0-9]* drawn blocks') { throw "No sig2scn1 remade terrain sheets confirmed; see $destination" }
        }
        if ($variant -eq 'remade' -and $Mode -ne 'Probe' -and $Renderer -eq 'gpu' -and $log -notmatch "renderer: the world's remade assets are drawn") {
            throw "Packages matched but GPU drawing was not confirmed; see $destination"
        }
        # Under -Quality the level decides the textures, so nothing is asked of them here.
        if ($Mode -ne 'Probe' -and $Textures -eq 'remade' -and !$Quality) {
            if ($Preset -eq 'Classic' -or $Renderer -eq 'cpu' -or $Filter -eq 'nearest') {
                Write-Warning 'Requested world textures intentionally remain original under Classic, nearest filtering or CPU diagnosis.'
            } else {
                $ready = [regex]::Match($log, 'textures: ([0-9]+) of ([0-9]+) ready before the world went up')
                if (!$ready.Success -or [int]$ready.Groups[1].Value -eq 0 -or $ready.Groups[1].Value -ne $ready.Groups[2].Value) {
                    throw "Requested remade world textures were not all confirmed ready; see $destination"
                }
                if ($log -notmatch '0 albedos on the stage.s actor images, 0 MiB') {
                    throw "Original archive actor policy not confirmed; see $destination"
                }
                # N12: a requested blend on a SIG map must say it is ready.
                if ($MaterialBlend -ne 'off' -and $Scene -like 'sig*' -and $log -notmatch 'material blend ready: ') {
                    throw "Requested material blend was not confirmed ready; see $destination"
                }
                # M8: the relief ground's variety, where its floor has a pair.
                if ($TerrainVariety -eq 'on' -and $Relief -ne 'off' -and $log -notmatch 'terrain variety ready: ') {
                    Write-Warning "M8's terrain variety was not confirmed ready (a floor without a slope pair draws none); see $destination"
                }
                # M9: the remade sheets' variety, where the flight draws remade sheets.
                if ($SheetVariety -eq 'on' -and $TerrainVariety -eq 'on' -and $log -match 'sheet variety census: [1-9]' -and $log -notmatch 'sheet variety: on ') {
                    Write-Warning "M9's sheet variety was not confirmed on although the flight draws remade sheets; see $destination"
                }
            }
        }
        if ($Mode -ne 'Probe' -and $Dressing -eq 'on' -and $Preset -eq 'Enhanced' -and $Renderer -eq 'gpu') {
            if ($log -match 'dressing: disabled|dressing: the device refused|dressing: no thread') { throw "Requested props failed to activate; see $destination" }
            # On a grassland the foliage (ADR 0209, on by default since round twenty-five) draws
            # the grass and shrubs in its own pass, so the props left (trees, rocks) may all
            # stand out of the first frame's view: its ground being ready confirms the dressing.
            if ($log -notmatch 'dressing: the first frame draws [1-9][0-9]* of' -and $log -notmatch "dressing: ${Scene}: the foliage's ground ready") { throw "No props confirmed drawn; see $destination" }
        }
        # The city roofs' raised tiers (Enhanced's column): since round
        # twelve the GPU world draws them under Enhanced's look whatever
        # -Dressing says (alone with it off), so the client says "solid but
        # undrawn", and why, only where they are not drawn: Classic's look
        # over Enhanced's rules (a -Levers departure), the CPU world, or a
        # build without their package. Classic's column raises none. Where
        # they stand solid on the GPU world under Enhanced and no line says
        # they were stood for drawing, something else kept them undrawn. And
        # a Classic flight the client calls Custom flies some column that is
        # not Classic's (a -Levers departure, or a column a later rule added
        # that the block does not set yet).
        if ($Mode -ne 'Probe' -and $log -match 'roof tiers: solid but undrawn: ([^\r\n]*)') {
            Write-Warning "The city roofs' raised tiers are solid but undrawn in this flight ($($Matches[1])); -Levers @{ MERCS_ROOF_TIERS='bare' } raises none; see $destination"
        }
        elseif ($Mode -ne 'Probe' -and $Preset -eq 'Enhanced' -and $Renderer -eq 'gpu' -and $log -match 'roof tiers: [1-9][0-9]* solid on' -and $log -notmatch 'roof tiers: [1-9][0-9]* stood|dressing: [1-9][0-9]* roof tiers stood') {
            Write-Warning "The city roofs' raised tiers stand solid but no line says they were drawn; see $destination"
        }
        if ($Preset -eq 'Classic' -and $log -match 'rules: the environment overrides .*; the flight is Custom') {
            Write-Warning "This Classic flight's rules are Custom, not Classic's column (a -Levers departure, or a column the Classic block misses: preset_restart's launcher test names it); see $destination"
        }
        if ($Mode -ne 'Probe' -and $Sky -eq 'remade') {
            if ($Preset -eq 'Classic' -or $Filter -eq 'nearest') { Write-Warning 'Classic, and nearest filtering, intentionally draw the original sky.' }
            elseif ($log -notmatch 'sky: remade' -or $log -match 'device will not draw the remade sky') { throw "Requested sky not activated; see $destination" }
        }
        # S7: the modern sky, asked for or the Enhanced preset's, is drawn
        # where the mission has a planet's dome and said so otherwise; S9: a
        # Solaris arena says it keeps the original's dome.
        if ($Mode -ne 'Probe' -and ($Sky -eq 'modern' -or (!$Sky -and $Preset -eq 'Enhanced')) -and $Filter -ne 'nearest' -and $Preset -ne 'Classic') {
            if ($log -notmatch 'sky: modern terms' -and $log -notmatch 'is not a planet.s dome' -and $log -notmatch 'a Solaris arena \(the owner.s Q8') { throw "Modern sky not confirmed drawn; see $destination" }
        }
        if ($Mode -eq 'Probe' -and $log -notmatch 'probes: all passed') { throw "Probe success summary missing; see $destination" }
        if ($Mode -eq 'SelfTest' -and @(Get-ChildItem -LiteralPath $destination -Filter '*.png').Count -eq 0) { throw "Self-test produced no PNGs; see $destination" }
        if ($Vr -ne 'off') {
            if ($log -notmatch 'first frame reached the runtime: the world in each eye') { throw "VR did not draw both eyes; see $destination" }
            if ($log -notmatch 'vr5: canopy HUD') { throw "V5 composition not activated; see $destination" }
            if ($VrHud -eq 'on' -and $log -notmatch 'vr: the status HUD (follows the head|stays on the cockpit)') { throw "N06 HUD placement not reported; see $destination" }
            if ($VrHud -eq 'on' -and $VrHudAnchor -eq 'head' -and $VrHudLayout -and $Preset -ne 'Classic' -and $log -notmatch "vr: the status HUD laid out as $VrHudLayout") { throw "N20 HUD layout $VrHudLayout not reported; see $destination" }
            if ($VrHud -eq 'on' -and $Preset -eq 'Classic' -and $VrClassicHud -ne 'off' -and $log -notmatch "vr: Classic's HUD drawn on one plane") { Write-Warning "Classic's headset HUD was not reported (B9); see $destination" }
            if ($VrHudPlacement -and $log -match 'MERCS_VR_HUD_PLACEMENT=.* the approved placement stays') { Write-Warning "The -VrHudPlacement file was refused and the approved placement flew; the reason is in $destination" }
        }
        if ($Renderer -eq 'cpu' -and $variant -eq 'remade') { Write-Warning 'CPU diagnostic draws archive faces; remade sheet collision may differ.' }
        Write-Output "Verified $variant $Preset $Renderer relief=${Relief}: $destination"
    } finally {
        if ($started -and !$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
}