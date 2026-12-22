use super::{Document, GAME_SECTION};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use std::ops::Range;

pub const GAME: &str = "GameUserSettings.ini";
pub const ENGINE: &str = "Engine.ini";

// Only scalar settings with a known file, section and key may enter a preset.
// In particular, do not infer support from r.*, sg.* or a shared section name.
const QUALITY: &str = "
    sg.ResolutionQuality sg.ViewDistanceQuality sg.AntiAliasingQuality sg.ShadowQuality
    sg.GlobalIlluminationQuality sg.ReflectionQuality sg.PostProcessQuality sg.TextureQuality
    sg.EffectsQuality sg.FoliageQuality sg.ShadingQuality sg.LandscapeQuality";
const STARTUP: &str = "
    FrameGenerationMethod FrameGenerationMultiplier DLSSQualityMode SuperResolutionSystem
    LowLatencyEnabled FSRQualityMode";
const DISPLAY: &str = "
    ResolutionSizeX ResolutionSizeY LastUserConfirmedResolutionSizeX LastUserConfirmedResolutionSizeY
    FullscreenMode LastConfirmedFullscreenMode PreferredFullscreenMode bUseDesiredScreenHeight
    DesiredScreenWidth DesiredScreenHeight LastUserConfirmedDesiredScreenWidth
    LastUserConfirmedDesiredScreenHeight bUseVSync bUseDynamicResolution FrameRateLimit
    DynamicResolutionFrameTarget bUseHDRDisplayOutput bUseHDRDisplayCalibration HDRDisplayOutputNits
    HDRPaperWhiteNits HDRUILuminanceNits bIsHDRUILuminanceSeparate bOCIOIsEnabled OCIOAsset
    OCIOColorSpace OCIODisplayView EnableDLSS bEnableDLFG FrameMultiplier bEnableReflex
    SuperResolutionQualityLevel";
const SHOOTER: &str = "
    GraphicsQuality AdvancedGraphicsQuality ScreenPercentage VSyncModeType FOVMultiplier
    bDontReduceGameResolutionInInventory bEnableHDROutput HDRDisplayMidLuminance
    HDRDisplayMinLuminance HDRDisplayMaxLuminance Gamma1 Gamma2 TheGammaCorrection
    bEnableColorGrading bEnableLowLightEnhancement bFilmGrain bUserMotionBlur bDisableBloom
    bDisableLightShafts bCinematicLightingMode DOFSettingInterpTime bDisableShadows
    bDistanceFieldShadowing bUseSSAO bUseDFAO bUseDistanceFieldAmbientOcclusion
    TrueSkyQuality bHighQualityAnisotropicFiltering HighQualityMaterials HighQualitySurfaces
    bHighQualityLODs bDisableHLOD LODScalar PreventDetailGraphics bExtraLevelStreamingDistance
    bUseLowQualityLevelStreaming ActiveLingeringWorldTiles GroundClutterDensity GroundClutterRadius
    FoliageInteractionQuantityLimit FoliageInteractionDistance FoliageInteractionDistanceLimit
    bEnableFoliageInteraction bEnableFluidInteraction bEnableFootstepDecals bEnableFootstepParticles
    bShowAmbientInsectsVFX bLowQualityVFX BubbleParticlesMultiplier bNoBloodEffects bDisablePaintings
    HFSQuality GUI3DWidgetQuality";
const CVARS: &str = "
    r.ScreenPercentage r.VSync t.MaxFPS r.Tonemapper.Sharpen r.Tonemapper.Quality
    r.Tonemapper.GrainQuantization r.VolumetricCloud r.VolumetricFog r.Fog r.SkyAtmosphere
    r.ShadowQuality r.Shadow.Virtual.Enable r.Shadow.CSM.MaxCascades r.Shadow.MaxResolution
    r.Shadow.DistanceScale r.ContactShadows r.DistanceFieldShadowing r.DistanceFieldAO
    r.AmbientOcclusionLevels r.AmbientOcclusionQuality r.Lumen.Reflections.Allow
    r.Lumen.DiffuseIndirect.Allow r.Lumen.Reflections.Contrast
    r.Lumen.ScreenProbeGather.RadianceCache.ProbeResolution r.DynamicGlobalIlluminationMethod
    r.ReflectionMethod r.Water.SingleLayer.Reflection r.Water.SingleLayer r.SSR.Quality
    r.SkylightIntensityMultiplier r.LightShaftQuality r.LightCulling.Quality r.ViewDistanceScale
    grass.SizeScale grass.DensityScale grass.Enable grass.CullDistanceScale foliage.LODDistanceScale
    foliage.DensityScale r.Foliage.WPODisableMultiplier r.BloomQuality r.DepthOfFieldQuality
    r.MotionBlur.Amount r.MotionBlurQuality r.DefaultFeature.MotionBlur r.DefaultFeature.Bloom
    r.EyeAdaptationQuality r.PostProcessing.DisableMaterials r.Color.Grading r.LensFlareQuality
    r.SceneColorFringeQuality ark.MaxActiveDestroyedMeshGeoCollectionCount FX.MaxCPUParticlesPerEmitter
    fx.MaxNiagaraGPUParticlesSpawnPerFrame fx.EnableNiagaraSpriteRendering r.MipMapLODBias
    r.Streaming.PoolSize r.Streaming.MipBias r.TextureStreaming r.Nanite.MaxPixelsPerEdge r.Nanite
    wp.Runtime.HLOD r.DetailMode r.MaxAnisotropy r.FidelityFX.FSR3.Enabled
    r.FidelityFX.FSR3.UseNativeDX12 r.FidelityFX.FSR3.QualityMode r.NGX.DLSS.Enable
    r.NGX.DLSS.Quality r.VT.EnableFeedback r.AOOverwriteSceneColor r.Shading.FurnaceTest
    r.Shading.FurnaceTest.SampleCount r.SetNearClipPlane r.GlobalMinDirectionalLightAngle
    r.RefractionQuality r.TemporalAA r.TemporalAA.Quality r.AntiAliasingMethod
    r.PostProcessAAQuality r.TSR.History.ScreenPercentage r.StaticMeshLODDistanceScale
    r.SkeletalMeshLODBias r.SubsurfaceScattering r.SSS.Quality r.ParticleLightQuality Gamma";

const GAME_SECTIONS: &[(&str, &[&str])] = &[
    ("[ScalabilityGroups]", &[QUALITY]),
    ("[Startup]", &[STARTUP, CVARS]),
    (GAME_SECTION, &[SHOOTER, DISPLAY, STARTUP, CVARS]),
    ("[/Script/Engine.GameUserSettings]", &[DISPLAY]),
    ("[Custom Cosmetics]", &[DISPLAY]),
];
const ENGINE_SECTIONS: &[(&str, &[&str])] = &[
    ("[/Script/Engine.RendererSettings]", &[CVARS, QUALITY]),
    ("[/Script/Engine.Engine]", &["DisplayGamma"]),
    ("[Startup]", &[CVARS, QUALITY]),
];
const SHARED_SECTIONS: &[(&str, &[&str])] = &[
    ("[SystemSettings]", &[CVARS, QUALITY]),
    ("[ConsoleVariables]", &[CVARS, QUALITY]),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Setting {
    pub file: &'static str,
    pub section: &'static str,
    pub key: &'static str,
}

pub type Values = BTreeMap<Setting, String>;

impl Setting {
    pub fn known(file: &str, section: &str, key: &str) -> Option<Self> {
        let (file, sections) = match file {
            GAME => (GAME, GAME_SECTIONS),
            ENGINE => (ENGINE, ENGINE_SECTIONS),
            _ => return None,
        };
        let &(section, groups) = sections
            .iter()
            .chain(SHARED_SECTIONS)
            .find(|(s, _)| s.eq_ignore_ascii_case(section))?;
        let key = groups
            .iter()
            .flat_map(|group| group.split_ascii_whitespace())
            .find(|k| k.eq_ignore_ascii_case(key))?;
        Some(Self { file, section, key })
    }

    pub fn accepts(self, value: &str) -> bool {
        if self.key == "OCIOAsset" {
            return value == "None"
                || (value.starts_with('/')
                    && value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"/_.-".contains(&b)));
        }
        value.eq_ignore_ascii_case("true")
            || value.eq_ignore_ascii_case("false")
            || value.parse::<f64>().is_ok_and(f64::is_finite)
    }
}

fn section(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if !line.starts_with('[') {
        return None;
    }
    // Even a malformed header ends the previous section.
    let Some((name, suffix)) = line.split_once(']') else {
        return Some("");
    };
    let suffix = suffix.trim_start();
    if suffix.is_empty() || comment(suffix) {
        Some(&line[..=name.len()])
    } else {
        Some("")
    }
}

fn comment(s: &str) -> bool {
    s.starts_with([';', '#']) || s.starts_with("//")
}

// Locate just the token, leaving whitespace, quotes, comments and line endings in place.
fn token(line: &str, rhs: &str) -> Option<Range<usize>> {
    let rhs = rhs.trim_start();
    let start = line.len() - rhs.len();
    let (range, suffix) = if let Some(quoted) = rhs.strip_prefix('"') {
        let end = quoted.find('"')?;
        (start + 1..start + 1 + end, &quoted[end + 1..])
    } else {
        let end = rhs
            .find([';', '#'])
            .unwrap_or(rhs.len())
            .min(rhs.find("//").unwrap_or(rhs.len()));
        (start..start + rhs[..end].trim_end().len(), &rhs[end..])
    };
    (suffix.trim().is_empty() || comment(suffix.trim_start())).then_some(range)
}

impl Document {
    // Repeated scalar assignments use the last occurrence. Keep earlier lines intact.
    fn positions(&self, file: &str) -> BTreeMap<Setting, (usize, Option<Range<usize>>)> {
        let mut positions = BTreeMap::new();
        let mut current = "";
        for (i, line) in self.lines.iter().enumerate() {
            if let Some(header) = section(line) {
                current = header;
            } else if let Some((lhs, rhs)) = line.split_once('=')
                && let Some(key) = Setting::known(file, current, lhs.trim())
            {
                let range = token(line, rhs).filter(|r| key.accepts(&line[r.clone()]));
                positions.insert(key, (i, range));
            }
        }
        positions
    }

    pub fn graphics(&self, file: &str) -> Values {
        self.positions(file)
            .into_iter()
            .filter_map(|(key, (i, range))| Some((key, self.lines[i][range?].to_owned())))
            .collect()
    }

    // A graphics-only GameUserSettings.ini may have no waypoints or ShooterGame section.
    // Shared engine sections alone are not evidence of a game user settings file.
    pub(super) fn has_game_graphics(&self) -> bool {
        self.graphics(GAME).keys().any(|key| {
            GAME_SECTIONS
                .iter()
                .any(|(section, _)| *section == key.section)
        })
    }

    pub fn with_graphics(&self, file: &str, saved: &Values) -> Result<Option<Self>> {
        let selected = || saved.iter().filter(|(k, _)| k.file == file);
        if selected().next().is_none() {
            return Ok(None);
        }
        let positions = self.positions(file);
        let mut edits = BTreeMap::new();
        let mut additions: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (&key, value) in selected() {
            ensure!(
                Setting::known(file, key.section, key.key) == Some(key) && key.accepts(value),
                "Unsupported preset value for {}",
                key.key
            );
            match positions.get(&key) {
                Some((i, Some(range))) => {
                    let mut line = self.lines[*i].clone();
                    if &line[range.clone()] != value {
                        line.replace_range(range.clone(), value);
                        edits.insert(*i, line);
                    }
                }
                Some((_, None)) => anyhow::bail!(
                    "Cannot safely replace {} in {} {}. Check the current value.",
                    key.key,
                    file,
                    key.section
                ),
                None => additions
                    .entry(key.section)
                    .or_default()
                    .push(format!("{}={value}", key.key)),
            }
        }
        if edits.is_empty() && additions.is_empty() {
            return Ok(None);
        }
        let mut lines = self.lines.clone();
        for (i, line) in edits {
            lines[i] = line;
        }
        let eol = self.line_ending();
        for (header, mut new) in additions {
            let at = if let Some(start) = lines
                .iter()
                .rposition(|l| section(l).is_some_and(|s| s.eq_ignore_ascii_case(header)))
            {
                (start + 1..lines.len())
                    .find(|&i| section(&lines[i]).is_some())
                    .unwrap_or(lines.len())
            } else {
                new.insert(0, header.to_owned());
                lines.len()
            };
            if at > 0 && !lines[at - 1].ends_with('\n') {
                lines[at - 1].push_str(eol);
            }
            lines.splice(at..at, new.into_iter().map(|line| line + eol));
        }
        let revised = Self::parse(self.encoding.encode(&lines.concat()))?;
        let actual = revised.graphics(file);
        ensure!(
            selected().all(|(k, v)| actual.get(k) == Some(v)),
            "Could not verify the revised graphics settings in {file}"
        );
        Ok(Some(revised))
    }
}
