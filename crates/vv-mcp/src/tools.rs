//! The tools and their arguments. Argument structs derive `JsonSchema`: the
//! MCP layer publishes them as the tools' input schemas.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq)]
pub enum ToolCall {
    GetProject,
    GetTimeline(TimelineArgs),
    GetClip(ClipArgs),
    NewProject,
    OpenProject(OpenProjectArgs),
    SaveProject(SaveProjectArgs),
    ImportMedia(ImportMediaArgs),
    ImportOtio(ImportOtioArgs),
    CreateTimeline(CreateTimelineArgs),
    RenameTimeline(RenameTimelineArgs),
    DuplicateTimeline(DuplicateTimelineArgs),
    AddTrack(AddTrackArgs),
    RemoveTrack(RemoveTrackArgs),
    MoveTrack(MoveTrackArgs),
    SetTrack(SetTrackArgs),
    SetTrackMixer(SetTrackMixerArgs),
    AddAudioEffect(AddAudioEffectArgs),
    RemoveAudioEffect(RemoveAudioEffectArgs),
    InsertClip(InsertClipArgs),
    Split(SplitArgs),
    DeleteClips(DeleteClipsArgs),
    DeleteRanges(DeleteRangesArgs),
    MoveClips(MoveClipsArgs),
    TrimClip(TrimClipArgs),
    SlipClip(SlipClipArgs),
    SetClipSpeed(SetClipSpeedArgs),
    SetClipProperties(SetClipPropertiesArgs),
    SetClipFilter(SetClipFilterArgs),
    RemoveClipFilter(RemoveClipFilterArgs),
    SetKeyframe(SetKeyframeArgs),
    RemoveKeyframe(RemoveKeyframeArgs),
    GenerateAudioEnvelope(GenerateAudioEnvelopeArgs),
    AddTitle(AddTitleArgs),
    EditTitle(EditTitleArgs),
    AddSolidColor(AddSolidColorArgs),
    AddAdjustmentClip(AddAdjustmentClipArgs),
    MakeCompoundClip(ClipsArgs),
    LinkClips(ClipsArgs),
    UnlinkClips(ClipsArgs),
    AddMarker(AddMarkerArgs),
    EditMarker(EditMarkerArgs),
    DeleteMarker(MarkerArgs),
    GetMarkers(TimelineArgs),
    SetClipColor(SetClipColorArgs),
    SetClipMasks(SetClipMasksArgs),
    SetTransition(SetTransitionArgs),
    SetCrossTransition(SetCrossTransitionArgs),
    RemoveMedia(RemoveMediaArgs),
    CreateFolder(CreateFolderArgs),
    RenameFolder(RenameFolderArgs),
    DeleteFolder(FolderIdArgs),
    MoveToFolder(MoveToFolderArgs),
    SetProcessingPrecision(SetProcessingPrecisionArgs),
    ExportOtio(ExportOtioArgs),
    RenderFrame(RenderFrameArgs),
    GetAudioLevels(AudioLevelsArgs),
    Export(ExportArgs),
    ExportStatus(JobArgs),
    CancelExport(JobArgs),
    Undo,
    Redo,
    GetState,
    ScreenshotUi,
    SetActiveTimeline(TimelineArgs),
    SetPlayhead(SetPlayheadArgs),
}

impl ToolCall {
    pub fn name(&self) -> &'static str {
        match self {
            ToolCall::GetProject => "get_project",
            ToolCall::GetTimeline(_) => "get_timeline",
            ToolCall::GetClip(_) => "get_clip",
            ToolCall::NewProject => "new_project",
            ToolCall::OpenProject(_) => "open_project",
            ToolCall::SaveProject(_) => "save_project",
            ToolCall::ImportMedia(_) => "import_media",
            ToolCall::ImportOtio(_) => "import_otio",
            ToolCall::CreateTimeline(_) => "create_timeline",
            ToolCall::RenameTimeline(_) => "rename_timeline",
            ToolCall::DuplicateTimeline(_) => "duplicate_timeline",
            ToolCall::AddTrack(_) => "add_track",
            ToolCall::RemoveTrack(_) => "remove_track",
            ToolCall::MoveTrack(_) => "move_track",
            ToolCall::SetTrack(_) => "set_track",
            ToolCall::SetTrackMixer(_) => "set_track_mixer",
            ToolCall::AddAudioEffect(_) => "add_audio_effect",
            ToolCall::RemoveAudioEffect(_) => "remove_audio_effect",
            ToolCall::InsertClip(_) => "insert_clip",
            ToolCall::Split(_) => "split",
            ToolCall::DeleteClips(_) => "delete_clips",
            ToolCall::DeleteRanges(_) => "delete_ranges",
            ToolCall::MoveClips(_) => "move_clips",
            ToolCall::TrimClip(_) => "trim_clip",
            ToolCall::SlipClip(_) => "slip_clip",
            ToolCall::SetClipSpeed(_) => "set_clip_speed",
            ToolCall::SetClipProperties(_) => "set_clip_properties",
            ToolCall::SetClipFilter(_) => "set_clip_filter",
            ToolCall::RemoveClipFilter(_) => "remove_clip_filter",
            ToolCall::SetKeyframe(_) => "set_keyframe",
            ToolCall::RemoveKeyframe(_) => "remove_keyframe",
            ToolCall::GenerateAudioEnvelope(_) => "generate_audio_envelope",
            ToolCall::AddTitle(_) => "add_title",
            ToolCall::EditTitle(_) => "edit_title",
            ToolCall::AddSolidColor(_) => "add_solid_color",
            ToolCall::AddAdjustmentClip(_) => "add_adjustment_clip",
            ToolCall::MakeCompoundClip(_) => "make_compound_clip",
            ToolCall::LinkClips(_) => "link_clips",
            ToolCall::UnlinkClips(_) => "unlink_clips",
            ToolCall::AddMarker(_) => "add_marker",
            ToolCall::EditMarker(_) => "edit_marker",
            ToolCall::DeleteMarker(_) => "delete_marker",
            ToolCall::GetMarkers(_) => "get_markers",
            ToolCall::SetClipColor(_) => "set_clip_color",
            ToolCall::SetClipMasks(_) => "set_clip_masks",
            ToolCall::SetTransition(_) => "set_transition",
            ToolCall::SetCrossTransition(_) => "set_cross_transition",
            ToolCall::RemoveMedia(_) => "remove_media",
            ToolCall::CreateFolder(_) => "create_folder",
            ToolCall::RenameFolder(_) => "rename_folder",
            ToolCall::DeleteFolder(_) => "delete_folder",
            ToolCall::MoveToFolder(_) => "move_to_folder",
            ToolCall::SetProcessingPrecision(_) => "set_processing_precision",
            ToolCall::ExportOtio(_) => "export_otio",
            ToolCall::RenderFrame(_) => "render_frame",
            ToolCall::GetAudioLevels(_) => "get_audio_levels",
            ToolCall::Export(_) => "export",
            ToolCall::ExportStatus(_) => "export_status",
            ToolCall::CancelExport(_) => "cancel_export",
            ToolCall::Undo => "undo",
            ToolCall::Redo => "redo",
            ToolCall::GetState => "get_state",
            ToolCall::ScreenshotUi => "screenshot_ui",
            ToolCall::SetActiveTimeline(_) => "set_active_timeline",
            ToolCall::SetPlayhead(_) => "set_playhead",
        }
    }

    /// Whether the call changes the project (or what the editor shows): an
    /// editor host holds these while the user is in the middle of a gesture.
    pub fn mutates(&self) -> bool {
        !matches!(
            self,
            ToolCall::GetProject
                | ToolCall::GetTimeline(_)
                | ToolCall::GetClip(_)
                | ToolCall::GetMarkers(_)
                | ToolCall::ExportOtio(_)
                | ToolCall::RenderFrame(_)
                | ToolCall::GetAudioLevels(_)
                | ToolCall::ExportStatus(_)
                | ToolCall::CancelExport(_)
                | ToolCall::GetState
                | ToolCall::ScreenshotUi
        )
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TimelineArgs {
    pub timeline_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ClipArgs {
    pub timeline_id: String,
    pub clip_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ClipsArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ImportOtioArgs {
    /// Path of an `.otio` file.
    pub path: String,
    /// When some of its media have the same file name as media already in
    /// the pool: `true` points the clips at the existing media, `false`
    /// (default) imports them again into a new folder.
    #[serde(default)]
    pub reuse_existing_media: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TrackKindArg {
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddTrackArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub kind: TrackKindArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTrackArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Track name as in `get_timeline`: "V1", "A2", ...
    pub track: String,
    #[serde(default)]
    pub muted: Option<bool>,
    #[serde(default)]
    pub solo: Option<bool>,
    /// Locked tracks are left alone by every edit tool.
    #[serde(default)]
    pub locked: Option<bool>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct InsertClipArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub media_id: String,
    /// Timeline frame where the clip starts. What is already there is
    /// overwritten (shortened, split or removed).
    pub at: i64,
    /// First media frame used (media frames, not timeline frames). Default 0.
    #[serde(default)]
    pub source_in: Option<i64>,
    /// Media frame after the last one used. Default: the end of the media
    /// (5 s for an image).
    #[serde(default)]
    pub source_out: Option<i64>,
    /// Video track name ("V1", ...). Default: the first unlocked one, created
    /// if there is none.
    #[serde(default)]
    pub video_track: Option<String>,
    /// Audio track for the first audio stream ("A1", ...); the other streams
    /// go on the following unlocked audio tracks, created as needed.
    #[serde(default)]
    pub audio_track: Option<String>,
    /// Put the media's video on the timeline. Default true.
    #[serde(default = "yes")]
    pub video: bool,
    /// Put the media's audio streams on the timeline. Default true.
    #[serde(default = "yes")]
    pub audio: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SplitArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline frame of the cut: the right halves start here.
    pub frame: i64,
    /// Only these clips; default every clip of the unlocked tracks crossing
    /// `frame`. Linked clips are not added automatically.
    #[serde(default)]
    pub clip_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct DeleteClipsArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Close the gaps, shifting everything after them on every unlocked
    /// track (their linked clips are deleted too). Default false.
    #[serde(default)]
    pub ripple: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct DeleteRangesArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// `[start, end)` timeline frame ranges; clips crossing an edge are cut
    /// there. Overlapping or touching ranges are merged.
    pub ranges: Vec<[i64; 2]>,
    /// Close the gaps on every unlocked track, keeping audio and video in
    /// sync. Default false.
    #[serde(default)]
    pub ripple: bool,
    /// Without `ripple`: only these tracks ("V1", "A1", ...). Default all
    /// unlocked tracks.
    #[serde(default)]
    pub tracks: Option<Vec<String>>,
    /// The ranges are frames of this media, not of the timeline: they are
    /// removed wherever that material is on the timeline (every use of it,
    /// wherever earlier cuts moved it). Without `ripple`, only the media's
    /// own clips are cut. The result lists the timeline ranges removed.
    #[serde(default)]
    pub media_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ClipMove {
    pub clip_id: String,
    /// New timeline start frame.
    pub start: i64,
    /// Destination track, of the same kind; default the current one.
    #[serde(default)]
    pub track: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveClipsArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// The moved clips overwrite what is at their destination. Linked clips
    /// are not moved along: list them too.
    pub moves: Vec<ClipMove>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EdgeArg {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TrimClipArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub edge: EdgeArg,
    /// New timeline frame of that edge (`end` is exclusive). Growing over
    /// a neighbour overwrites it; the media's length is the limit.
    pub frame: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipPropertiesArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Percent, 0-100.
    #[serde(default)]
    pub opacity: Option<f32>,
    /// `[x, y]` displacement in timeline pixels from the center, Y up.
    #[serde(default)]
    pub position: Option<[f32; 2]>,
    /// `[x, y]` magnification, 1 = original size.
    #[serde(default)]
    pub scale: Option<[f32; 2]>,
    /// Degrees, clockwise.
    #[serde(default)]
    pub rotation: Option<f32>,
    /// Audio gain in dB, 0 = unchanged.
    #[serde(default)]
    pub gain_db: Option<f32>,
    /// A disabled clip is neither seen nor heard.
    #[serde(default)]
    pub disabled: Option<bool>,
    /// Fade in length, in timeline frames.
    #[serde(default)]
    pub fade_in: Option<i64>,
    /// Fade out length, in timeline frames.
    #[serde(default)]
    pub fade_out: Option<i64>,
    /// `[r, g, b, a]` in 0-1: the fill of a solid color clip. Not the clip's
    /// color on the timeline: that is `set_clip_color`.
    #[serde(default)]
    pub fill_color: Option<[f32; 4]>,
    /// Makes the clips track mattes: hidden, they cut out the layer below
    /// them (e.g. a title over a video, "luma": the video shows only through
    /// the letters). "none" makes them ordinary clips again.
    #[serde(default)]
    pub matte: Option<MatteArg>,
    /// Compositing blend mode (`normal`, `multiply`, `screen`, `overlay`, `add`, ...).
    #[serde(default)]
    pub blend_mode: Option<BlendModeArg>,
    /// Flip horizontally.
    #[serde(default)]
    pub flip_h: Option<bool>,
    /// Flip vertically.
    #[serde(default)]
    pub flip_v: Option<bool>,
    /// Crop `[left, right, top, bottom]` in pixels.
    #[serde(default)]
    pub crop: Option<[f32; 4]>,
    /// Transform anchor point `[x, y]` in pixels from clip center.
    #[serde(default)]
    pub anchor: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlendModeArg {
    Normal,
    Add,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Subtract,
    Divide,
}

impl BlendModeArg {
    pub fn to_core(self) -> vv_core::BlendMode {
        use vv_core::BlendMode as B;
        match self {
            Self::Normal => B::Normal,
            Self::Add => B::Add,
            Self::Multiply => B::Multiply,
            Self::Screen => B::Screen,
            Self::Overlay => B::Overlay,
            Self::Darken => B::Darken,
            Self::Lighten => B::Lighten,
            Self::ColorDodge => B::ColorDodge,
            Self::ColorBurn => B::ColorBurn,
            Self::HardLight => B::HardLight,
            Self::SoftLight => B::SoftLight,
            Self::Difference => B::Difference,
            Self::Exclusion => B::Exclusion,
            Self::Subtract => B::Subtract,
            Self::Divide => B::Divide,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatteArg {
    None,
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

impl MatteArg {
    pub fn mode(self) -> Option<vv_core::MatteMode> {
        use vv_core::MatteMode as M;
        match self {
            Self::None => None,
            Self::Alpha => Some(M::Alpha),
            Self::AlphaInverted => Some(M::AlphaInverted),
            Self::Luma => Some(M::Luma),
            Self::LumaInverted => Some(M::LumaInverted),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddTitleArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub text: String,
    /// Timeline start frame; what is there on the track is overwritten.
    pub at: i64,
    /// In timeline frames. Default 5 s.
    #[serde(default)]
    pub duration: Option<i64>,
    /// Video track ("V1", ...). Default: the first unlocked one.
    #[serde(default)]
    pub track: Option<String>,
    /// Font size in timeline pixels.
    #[serde(default)]
    pub size: Option<f32>,
    /// `[r, g, b, a]` in 0-1.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    /// `[x, y]` from the center of the frame in timeline pixels, Y up.
    #[serde(default)]
    pub position: Option<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddSolidColorArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline start frame; what is there on the track is overwritten.
    pub at: i64,
    /// In timeline frames. Default 5 s.
    #[serde(default)]
    pub duration: Option<i64>,
    /// Video track ("V1", ...). Default: the first unlocked one.
    #[serde(default)]
    pub track: Option<String>,
    /// `[r, g, b, a]` in 0-1.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddAdjustmentClipArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline start frame; what is there on the track is overwritten.
    pub at: i64,
    /// In timeline frames. Default 5 s.
    #[serde(default)]
    pub duration: Option<i64>,
    /// Video track ("V1", ...). Default: the first unlocked one.
    #[serde(default)]
    pub track: Option<String>,
}

/// The editor's palette for clips and markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PaletteColor {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Indigo,
    Purple,
    Magenta,
    Rose,
    Slate,
    Gray,
}

/// A clip's color on the timeline: a palette color, or `none` for the
/// default one of its kind (blue video, green audio...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ClipColorArg {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Indigo,
    Purple,
    Magenta,
    Rose,
    Slate,
    Gray,
    None,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipColorArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// How the clips look on the timeline, to tag them (e.g. takes to
    /// review). It does not change the picture.
    pub color: ClipColorArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipMasksArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// A video clip. On an adjustment clip the masks limit where its
    /// filters apply; on any other clip, where the clip shows.
    pub clip_id: String,
    /// Replaces the clip's masks; empty removes them. They combine in
    /// order, each by its `mode`.
    pub masks: Vec<MaskArg>,
}

/// Coordinates are pixels of the timeline from the center of the clip as
/// it shows at zoom 1, Y up; the clip's transform moves the mask with it.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MaskArg {
    pub shape: MaskShapeArg,
    /// Show (or process) outside the shape instead of inside.
    #[serde(default)]
    pub invert: bool,
    /// How it combines with the masks before it (default `add`).
    #[serde(default)]
    pub mode: Option<MaskModeArg>,
    /// Default `[0, 0]`.
    #[serde(default)]
    pub center: Option<[f32; 2]>,
    /// Rectangle and ellipse: `[width, height]`. Default half the timeline.
    #[serde(default)]
    pub size: Option<[f32; 2]>,
    /// Degrees, clockwise.
    #[serde(default)]
    pub rotation: Option<f32>,
    /// Rectangle: corner radius in pixels.
    #[serde(default)]
    pub roundness: Option<f32>,
    /// Width in pixels of the soft edge.
    #[serde(default)]
    pub feather: Option<f32>,
    /// Pixels the shape grows (negative: shrinks).
    #[serde(default)]
    pub expansion: Option<f32>,
    /// 0-100, default 100.
    #[serde(default)]
    pub opacity: Option<f32>,
    /// Path: the vertices `[x, y]` of the closed polygon, relative to
    /// `center`. At least 3.
    #[serde(default)]
    pub points: Option<Vec<[f32; 2]>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MaskShapeArg {
    Rectangle,
    Ellipse,
    Path,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MaskModeArg {
    Add,
    Subtract,
    Intersect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKindArg {
    Push,
    CrossDissolve,
    SmoothCut,
    Shadertoy,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShadertoyTransitionPresetArg {
    LinearCrossfade,
    LinearWipe,
    ColorFlashFade,
    RadialClockWipe,
    LumaMatteDissolve,
    PushSlide,
    IrisCircleOpen,
    ZoomScaleInOut,
    MosaicPixelate,
    CheckerboardGridWipe,
    WaveSineDisplacement,
    SwirlTwirl,
    ChromaticAberrationSlide,
    PageCurl,
    SimplexNoiseBurn,
    DirectionalMotionBlurWipe,
    ZoomRadialBlur,
    DigitalGlitchSpectralDrift,
    GlassPrismRefraction,
    RaymarchedHeightfieldMorphing,
}

impl ShadertoyTransitionPresetArg {
    pub fn to_core(self) -> vv_core::ShadertoyTransitionPreset {
        use vv_core::ShadertoyTransitionPreset as P;
        match self {
            Self::LinearCrossfade => P::LinearCrossfade,
            Self::LinearWipe => P::LinearWipe,
            Self::ColorFlashFade => P::ColorFlashFade,
            Self::RadialClockWipe => P::RadialClockWipe,
            Self::LumaMatteDissolve => P::LumaMatteDissolve,
            Self::PushSlide => P::PushSlide,
            Self::IrisCircleOpen => P::IrisCircleOpen,
            Self::ZoomScaleInOut => P::ZoomScaleInOut,
            Self::MosaicPixelate => P::MosaicPixelate,
            Self::CheckerboardGridWipe => P::CheckerboardGridWipe,
            Self::WaveSineDisplacement => P::WaveSineDisplacement,
            Self::SwirlTwirl => P::SwirlTwirl,
            Self::ChromaticAberrationSlide => P::ChromaticAberrationSlide,
            Self::PageCurl => P::PageCurl,
            Self::SimplexNoiseBurn => P::SimplexNoiseBurn,
            Self::DirectionalMotionBlurWipe => P::DirectionalMotionBlurWipe,
            Self::ZoomRadialBlur => P::ZoomRadialBlur,
            Self::DigitalGlitchSpectralDrift => P::DigitalGlitchSpectralDrift,
            Self::GlassPrismRefraction => P::GlassPrismRefraction,
            Self::RaymarchedHeightfieldMorphing => P::RaymarchedHeightfieldMorphing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DirectionArg {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EaseArg {
    None,
    In,
    Out,
    InOut,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTransitionArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Video clips.
    pub clip_ids: Vec<String>,
    /// `start`: the clip enters; `end`: it leaves.
    pub edge: EdgeArg,
    /// `push` (default) slides the clip in or out of the frame;
    /// `cross_dissolve` fades it against what is below; `smooth_cut` morphs
    /// with optical flow; `shadertoy` runs a GPU shader transition preset
    /// (pick via `shadertoy_preset`); `none` removes the transition from that
    /// edge. Not given: the kind already on that edge.
    #[serde(default)]
    pub kind: Option<TransitionKindArg>,
    /// Preset when `kind` is `shadertoy` (20 built-in GPU shader transitions,
    /// default `linear_crossfade`).
    #[serde(default)]
    pub shadertoy_preset: Option<ShadertoyTransitionPresetArg>,
    /// Timeline frames from the edge, at most the clip's length. Default
    /// 0.45 s, or the value already set on that edge (as for the options
    /// below).
    #[serde(default)]
    pub duration: Option<i64>,
    /// Where the picture moves on screen. Default `right`.
    #[serde(default)]
    pub direction: Option<DirectionArg>,
    /// Default `in_out`.
    #[serde(default)]
    pub ease: Option<EaseArg>,
    /// Strength of the ease, 0-1. Default 0.5.
    #[serde(default)]
    pub curve: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddMarkerArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline frame.
    pub at: i64,
    /// In timeline frames; 0 (default) marks a single frame.
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    /// Default yellow.
    #[serde(default)]
    pub color: Option<PaletteColor>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct EditMarkerArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub marker_id: String,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub color: Option<PaletteColor>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MarkerArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub marker_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct OpenProjectArgs {
    /// Path of a `.vvproj` file.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SaveProjectArgs {
    /// Where to save; omitted, the project's current file.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ImportMediaArgs {
    /// Video, audio or image files. Files already in the media pool are
    /// skipped.
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CreateTimelineArgs {
    pub name: String,
    /// Takes fps and resolution from this media (its video, if any).
    #[serde(default)]
    pub from_media: Option<String>,
    /// Frames per second as `[numerator, denominator]`, e.g. `[30000, 1001]`.
    /// Default 25, or the media's with `from_media`.
    #[serde(default)]
    pub fps: Option<[i32; 2]>,
    /// `[width, height]` in pixels. Default 1920x1080, or the media's with
    /// `from_media`.
    #[serde(default)]
    pub resolution: Option<[u32; 2]>,
}

/// What a tool returns: JSON for the agent, plus an image for the visual
/// tools.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub value: serde_json::Value,
    pub image_png: Option<Vec<u8>>,
}

impl ToolOutput {
    pub fn json(value: serde_json::Value) -> Self {
        Self {
            value,
            image_png: None,
        }
    }
}

/// A failed call, reported to the agent as a tool error (not a protocol
/// error) with this message.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolError(pub String);

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub type ToolResult = Result<ToolOutput, ToolError>;

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenderFrameArgs {
    pub timeline_id: String,
    /// Timeline frame.
    pub frame: i64,
    /// Width of the image in pixels, at most the timeline's; the height
    /// keeps the aspect ratio. Default 960.
    #[serde(default)]
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AudioLevelsArgs {
    /// Measure a media file (its frames and fps)...
    #[serde(default)]
    pub media_id: Option<String>,
    /// ...which of its audio streams, default 0...
    #[serde(default)]
    pub stream: Option<usize>,
    /// ...or what a timeline plays, all audible tracks mixed (its frames).
    #[serde(default)]
    pub timeline_id: Option<String>,
    /// First frame measured.
    pub start: i64,
    /// Frame after the last one measured.
    pub end: i64,
    /// Frames per measurement window, default 1. At most 20000 windows per
    /// call.
    #[serde(default)]
    pub window: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ExportArgs {
    pub timeline_id: String,
    /// Output file, e.g. `/home/me/out.mp4` (H.264 + AAC).
    pub path: String,
    /// `[start, end)` timeline frames; default the whole timeline.
    #[serde(default)]
    pub range: Option<[i64; 2]>,
    /// Output size as a percentage of the timeline resolution, default 100.
    #[serde(default)]
    pub scale_percent: Option<u32>,
    /// Include the audio. Default true.
    #[serde(default = "yes")]
    pub audio: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct JobArgs {
    pub job_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveTrackArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Track name as in `get_timeline`: "V2", "A2", ... Cannot remove the last track of its kind.
    pub track: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TrackMoveDirectionArg {
    Up,
    Down,
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveTrackArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Track name as in `get_timeline`: "V1", "V2", "A1", "A2", ...
    pub track: String,
    /// Relative move in visual order: `up`, `down`, `top`, `bottom`.
    /// For video tracks, `up`/`top` puts the track higher in compositing order (on top).
    /// For audio tracks, `up`/`top` moves it toward A1.
    #[serde(default)]
    pub direction: Option<TrackMoveDirectionArg>,
    /// Explicit 1-based target number within the same kind (e.g. `2` moves V1 to become V2,
    /// or A1 to become A2). Mutually exclusive with `direction`.
    #[serde(default)]
    pub position: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTrackMixerArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Audio track name ("A1", "A2", ...) or `"master"`.
    pub channel: String,
    /// Track volume in dB (`-100` to `+30`, 0 = unity).
    #[serde(default)]
    pub gain_db: Option<f32>,
    /// Stereo pan (`-1.0` full left, `0.0` center, `1.0` full right).
    #[serde(default)]
    pub pan: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioEffectKindArg {
    Normalize,
    Equalizer,
    MultibandCompressor,
    Mono,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddAudioEffectArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Audio track name ("A1", "A2", ...) or `"master"`.
    pub channel: String,
    pub kind: AudioEffectKindArg,
    /// Target level in dB/LUFS when `kind` is `normalize` (default `-1.0`).
    #[serde(default)]
    pub target_db: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveAudioEffectArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Audio track name ("A1", "A2", ...) or `"master"`.
    pub channel: String,
    /// 0-based index in the channel strip's `effects` list.
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SlipClipArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Frames to slide the underlying media inside the clip (positive or negative).
    pub delta: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpeedFitArg {
    Ripple,
    KeepLength,
    Resize,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipSpeedArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Constant speed multiplier (e.g. `0.5` half speed, `2.0` double speed).
    #[serde(default)]
    pub speed: Option<f64>,
    /// Preserve audio pitch when retiming (default `true`).
    #[serde(default = "yes")]
    pub pitch_correction: bool,
    /// How clip length adapts: `keep_length`, `resize`, or `ripple` (default `resize`).
    #[serde(default)]
    pub fit: Option<SpeedFitArg>,
    /// Freeze clips on this timeline frame (sets freeze frame).
    #[serde(default)]
    pub freeze_at: Option<i64>,
    /// Set `true` to clear an active freeze frame.
    #[serde(default)]
    pub unfreeze: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FilterKindArg {
    ColorCorrection,
    Exposure,
    BoxBlur,
    GaussianBlur,
    DropShadow,
    Shadertoy,
    P5Canvas,
    BackgroundRemoval,
    ChromaKey,
}

impl FilterKindArg {
    pub fn to_core(self) -> vv_core::FilterKind {
        use vv_core::FilterKind as K;
        match self {
            Self::ColorCorrection => K::ColorCorrection,
            Self::Exposure => K::Exposure,
            Self::BoxBlur => K::BoxBlur,
            Self::GaussianBlur => K::GaussianBlur,
            Self::DropShadow => K::DropShadow,
            Self::Shadertoy => K::Shadertoy,
            Self::P5Canvas => K::P5Canvas,
            Self::BackgroundRemoval => K::BackgroundRemoval,
            Self::ChromaKey => K::ChromaKey,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlurDirectionArg {
    Both,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GradePresetArg {
    Neutral,
    BlackAndWhite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShadertoyPresetArg {
    Plasma,
    CyberpunkGrid,
    Raymarching,
    RippleWarp,
    CrtScanlines,
    VhsGlitch,
    AudioVisualizer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum P5PresetArg {
    AsciiColor,
    AsciiMono,
    ParticleSampler,
    WaveMatrix,
    SpectrumRings,
    GlitchPixelSort,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum P5BlendModeArg {
    Normal,
    Add,
    Screen,
    Multiply,
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BgReplaceModeArg {
    Transparent,
    SolidColor,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipFilterArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub kind: FilterKindArg,
    /// Enable or bypass this filter (default `true` when adding).
    #[serde(default)]
    pub enabled: Option<bool>,
    /// `box_blur`, `gaussian_blur`, `drop_shadow`: blur/softness radius in timeline pixels.
    #[serde(default)]
    pub radius: Option<f32>,
    /// `box_blur`, `gaussian_blur`: `both`, `horizontal`, or `vertical`.
    #[serde(default)]
    pub blur_direction: Option<BlurDirectionArg>,
    /// `exposure`: stops (`-20`..`+20`). `drop_shadow`: opacity (`0`..`100`).
    #[serde(default)]
    pub amount: Option<f32>,
    /// `drop_shadow`: `[x, y]` offset in pixels.
    #[serde(default)]
    pub offset: Option<[f32; 2]>,
    /// `drop_shadow`: spread/grow in pixels (`0`..`100`).
    #[serde(default)]
    pub grow: Option<f32>,
    /// `drop_shadow`: shadow color `[r, g, b, a]` in `0..1`.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    /// `color_correction`: apply built-in preset (`neutral`, `black_and_white`).
    #[serde(default)]
    pub grade_preset: Option<GradePresetArg>,
    /// `color_correction`: master saturation (`0`..`2`, `1` neutral).
    #[serde(default)]
    pub saturation: Option<f32>,
    /// `color_correction`: shadows/midtones/highlights/offset luma (`-1`..`1`).
    #[serde(default)]
    pub shadows_luma: Option<f32>,
    #[serde(default)]
    pub midtones_luma: Option<f32>,
    #[serde(default)]
    pub highlights_luma: Option<f32>,
    #[serde(default)]
    pub offset_luma: Option<f32>,
    /// `shadertoy`: built-in shader preset.
    #[serde(default)]
    pub shadertoy_preset: Option<ShadertoyPresetArg>,
    /// `shadertoy` or `p5_canvas`: custom WGSL/JS code.
    #[serde(default)]
    pub code: Option<String>,
    /// `shadertoy`: time speed multiplier.
    #[serde(default)]
    pub speed: Option<f32>,
    /// `shadertoy` or `p5_canvas`: 4 custom parameter values `[p0, p1, p2, p3]`.
    #[serde(default)]
    pub params: Option<[f32; 4]>,
    /// `p5_canvas`: built-in P5 sketch preset.
    #[serde(default)]
    pub p5_preset: Option<P5PresetArg>,
    /// `p5_canvas`: canvas blend mode over source video.
    #[serde(default)]
    pub p5_blend_mode: Option<P5BlendModeArg>,
    /// `background_removal`: alpha threshold (`0`..`1`).
    #[serde(default)]
    pub threshold: Option<f32>,
    /// `background_removal`: edge softness (`0.001`..`0.5`).
    #[serde(default)]
    pub softness: Option<f32>,
    /// `background_removal` / `chroma_key`: edge choke (`-1`..`1`).
    #[serde(default)]
    pub choke: Option<f32>,
    /// `background_removal`: edge feather in mask texels (`0`..`16`).
    #[serde(default)]
    pub feather: Option<f32>,
    /// `background_removal` / `chroma_key`: invert matte.
    #[serde(default)]
    pub invert: Option<bool>,
    /// `background_removal`: `transparent` or `solid_color`.
    #[serde(default)]
    pub bg_mode: Option<BgReplaceModeArg>,
    /// `background_removal`: solid replacement RGBA `[r, g, b, a]` in `0..1` (default green).
    #[serde(default)]
    pub bg_color: Option<[f32; 4]>,
    /// `background_removal`: optional FP32 hypothesis index (`0..=2`).
    #[serde(default)]
    pub hypothesis: Option<u8>,
    /// `chroma_key`: target color to key out `[r, g, b, a]` in `0..1` (default green `[0, 1, 0, 1]`).
    #[serde(default)]
    pub key_color: Option<[f32; 4]>,
    /// `chroma_key`: chroma similarity threshold (`0`..`1`, default `0.35`).
    #[serde(default)]
    pub similarity: Option<f32>,
    /// `chroma_key`: edge smoothness (`0.001`..`0.5`, default `0.10`).
    #[serde(default)]
    pub smoothness: Option<f32>,
    /// `chroma_key`: key-color spill suppression (`0`..`1`, default `0.50`).
    #[serde(default)]
    pub spill: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveClipFilterArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Filter kind to remove. Omit to remove all filters from the clips.
    #[serde(default)]
    pub kind: Option<FilterKindArg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetCrossTransitionArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Id of the left clip at the cut; the immediately touching clip to its right
    /// on the same video track forms the transition pair.
    pub left_clip_id: String,
    /// `push`, `cross_dissolve`, `smooth_cut`, `shadertoy`, or `none` to remove.
    #[serde(default)]
    pub kind: Option<TransitionKindArg>,
    /// Preset when `kind` is `shadertoy`.
    #[serde(default)]
    pub shadertoy_preset: Option<ShadertoyTransitionPresetArg>,
    /// Total duration in timeline frames across the cut.
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub direction: Option<DirectionArg>,
    #[serde(default)]
    pub ease: Option<EaseArg>,
    #[serde(default)]
    pub curve: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignArg {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct EditTitleArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub size: Option<f32>,
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    #[serde(default)]
    pub position: Option<[f32; 2]>,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_weight: Option<u16>,
    #[serde(default)]
    pub italic: Option<bool>,
    #[serde(default)]
    pub align: Option<TextAlignArg>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InterpolationArg {
    Hold,
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl InterpolationArg {
    pub fn to_core(self) -> vv_core::Interpolation {
        use vv_core::Interpolation as I;
        match self {
            Self::Hold => I::Hold,
            Self::Linear => I::Linear,
            Self::EaseIn => I::EaseIn,
            Self::EaseOut => I::EaseOut,
            Self::EaseInOut => I::EaseInOut,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeyframeParamArg {
    PositionX,
    PositionY,
    ScaleX,
    ScaleY,
    Rotation,
    Opacity,
    AnchorX,
    AnchorY,
    CropLeft,
    CropRight,
    CropTop,
    CropBottom,
    GainDb,
    FilterRadius,
    FilterAmount,
    FilterGrow,
    FilterOffsetX,
    FilterOffsetY,
    FilterParam,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetKeyframeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub param: KeyframeParamArg,
    /// Required when `param` is `filter_*`.
    #[serde(default)]
    pub filter_kind: Option<FilterKindArg>,
    /// 0..=3 parameter slot when `param` is `filter_param`
    /// (`shadertoy`/`p5_canvas` params 0..3; `background_removal` 0=threshold, 1=softness, 2=choke, 3=feather;
    /// `chroma_key` 0=similarity, 1=smoothness, 2=spill, 3=choke).
    #[serde(default)]
    pub param_index: Option<usize>,
    /// Timeline frame where the keyframe is placed (converted to clip source frame automatically).
    pub timeline_frame: i64,
    pub value: f32,
    /// Default `linear`.
    #[serde(default)]
    pub interpolation: Option<InterpolationArg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveKeyframeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub param: KeyframeParamArg,
    #[serde(default)]
    pub filter_kind: Option<FilterKindArg>,
    #[serde(default)]
    pub param_index: Option<usize>,
    /// Timeline frame of the keyframe to remove.
    pub timeline_frame: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EnvelopeBandPresetArg {
    Rms,
    SubBass,
    Bass,
    LowMids,
    HighMids,
    Highs,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct GenerateAudioEnvelopeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Target clip whose parameter receives the generated audio-reactive keyframes.
    pub clip_id: String,
    pub param: KeyframeParamArg,
    /// Required when `param` is `filter_*`.
    #[serde(default)]
    pub filter_kind: Option<FilterKindArg>,
    /// 0..=3 when `param` is `filter_param`.
    #[serde(default)]
    pub param_index: Option<usize>,
    /// Optional media id to analyze instead of the timeline audio mix.
    #[serde(default)]
    pub media_id: Option<String>,
    /// Audio stream index when `media_id` is set (default `0`).
    #[serde(default)]
    pub stream: Option<usize>,
    /// Frequency analysis preset (`rms`, `sub_bass`, `bass`, `low_mids`, `high_mids`, `highs`).
    #[serde(default)]
    pub band_preset: Option<EnvelopeBandPresetArg>,
    /// Custom FFT band `[low_hz, high_hz]` (overrides `band_preset`).
    #[serde(default)]
    pub custom_band_hz: Option<[f32; 2]>,
    /// Envelope attack time in ms (default `10`).
    #[serde(default)]
    pub attack_ms: Option<f32>,
    /// Envelope release time in ms (default `50`).
    #[serde(default)]
    pub release_ms: Option<f32>,
    /// Noise floor threshold `0..1` (default `0.0`).
    #[serde(default)]
    pub threshold: Option<f32>,
    /// Sensitivity multiplier (default `1.0`).
    #[serde(default)]
    pub sensitivity: Option<f32>,
    /// Output minimum value mapped to silence (default `0.0`).
    #[serde(default)]
    pub min_out: Option<f32>,
    /// Output maximum value mapped to peak signal (default `1.0`).
    #[serde(default)]
    pub max_out: Option<f32>,
    /// Invert envelope polarity (default `false`).
    #[serde(default)]
    pub invert: bool,
    /// Use dedicated transient/beat peak detector instead of continuous envelope.
    #[serde(default)]
    pub peak_detector: bool,
    /// Peak threshold `0..1` when `peak_detector` is true (default `0.5`).
    #[serde(default)]
    pub peak_threshold: Option<f32>,
    /// Minimum frames between detected peaks (default `4`).
    #[serde(default)]
    pub peak_min_distance: Option<usize>,
    /// Peak decay length in frames (default `3`).
    #[serde(default)]
    pub peak_decay_frames: Option<usize>,
    /// Simplification tolerance to reduce keyframe count (default `0.01`, `0` keeps every frame).
    #[serde(default)]
    pub simplify_tolerance: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenameTimelineArgs {
    pub timeline_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct DuplicateTimelineArgs {
    pub timeline_id: String,
    /// Optional name for the duplicated timeline.
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveMediaArgs {
    pub media_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CreateFolderArgs {
    pub name: String,
    #[serde(default)]
    pub parent_folder_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenameFolderArgs {
    pub folder_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct FolderIdArgs {
    pub folder_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveToFolderArgs {
    /// Destination folder id, or omit/`null` to move to the media pool root.
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub media_ids: Vec<String>,
    #[serde(default)]
    pub subfolder_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PrecisionArg {
    Standard,
    High,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetProcessingPrecisionArgs {
    pub precision: PrecisionArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ExportOtioArgs {
    pub timeline_id: String,
    /// Output `.otio` file path.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetPlayheadArgs {
    /// Timeline frame to jump the editor playhead to.
    pub frame: i64,
}
