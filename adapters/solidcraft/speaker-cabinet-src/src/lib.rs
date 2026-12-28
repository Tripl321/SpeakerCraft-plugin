wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

mod acoustic_core;
mod sim;

use std::f64::consts::PI;

use crate::acoustic_core::{
    horn_flare_constant_per_m, horn_length_m, horn_mouth_area_m2,
};
use craft::plugin::commands;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::dialog_provider::Guest as DialogGuest;
use exports::craft::plugin::entry::Guest as EntryGuest;
use serde_json::{Map, Value, json};
use sim::{
    RIPPLE_DB, driver_displacement_mm3, max_port_diameter_for_depth, port_area_ratio, port_length_m,
    sealed, sealed_peak_db, vented_f3_ratio, vented_optimal_h, vented_peak_db,
};

/// Minsta material mellan hål och kavitetens väggar.
const EDGE_MM: f64 = 8.0;
/// Minsta material mellan elementhål, port och varandra.
const GAP_MM: f64 = 15.0;
/// Luft kvar mellan portrörets ände och bakre innerväggen.
const BACK_CLEARANCE_MM: f64 = 10.0;
const MIN_PORT_DIAMETER_MM: f64 = 25.0;
const MAX_MANUAL_PORT_DIAMETER_MM: f64 = 1000.0;
/// Automatisk portdiameter som andel av elementets effektiva diameter (≈ 12 % av Sd).
const AUTO_PORT_DIAMETER_RATIO: f64 = 0.35;
/// Under denna portarea/Sd varnar vi för blåsljud.
const MIN_PORT_AREA_RATIO: f64 = 0.08;
const MDF_THICKNESS_MM: f64 = 18.0;
const PLYWOOD_THICKNESS_MM: f64 = 15.0;
const BODY_NAME: &str = "Högtalarlåda";
const HORN_MOUTH_AREA_WARNING_M2: f64 = 1.0;
const HORN_LENGTH_WARNING_M: f64 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum BoxType {
    Sealed,
    Vented,
}

#[derive(Debug)]
struct FieldError {
    field: &'static str,
    reason: String,
}

impl FieldError {
    fn new(field: &'static str, reason: impl Into<String>) -> Self {
        Self { field, reason: reason.into() }
    }
}

#[derive(Clone)]
struct Input {
    box_type: BoxType,
    width_mm: f64,
    height_mm: f64,
    depth_mm: f64,
    material: String,
    thickness_mm: f64,
    driver_count: u32,
    fs_hz: f64,
    qts: f64,
    vas_l: f64,
    sd_cm2: f64,
    cutout_mm: f64,
    manual_port: bool,
    port_count: u32,
    port_diameter_mm: f64,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            box_type: BoxType::Vented,
            width_mm: 240.0,
            height_mm: 420.0,
            depth_mm: 300.0,
            material: "mdf".into(),
            thickness_mm: MDF_THICKNESS_MM,
            driver_count: 1,
            fs_hz: 45.0,
            qts: 0.42,
            vas_l: 45.0,
            sd_cm2: 220.0,
            cutout_mm: 185.0,
            manual_port: false,
            port_count: 1,
            port_diameter_mm: 53.0,
        }
    }
}

struct Hole {
    x_mm: f64,
    z_mm: f64,
}

struct PortPlan {
    count: u32,
    diameter_mm: f64,
    length_mm: f64,
    area_ratio: f64,
    depth_avail_mm: f64,
}

struct VentedPlan {
    fb_hz: f64,
    f3_hz: f64,
    peak_db: f64,
    port: PortPlan,
    suggested_diameter_mm: f64,
}

struct Plan {
    input: Input,
    gross_internal_l: f64,
    net_volume_l: f64,
    sd_eff_cm2: f64,
    vas_eff_l: f64,
    sealed_qtc: f64,
    sealed_fc_hz: f64,
    sealed_f3_hz: f64,
    sealed_peak_db: f64,
    vented: Option<VentedPlan>,
    driver_holes: Vec<Hole>,
    port_holes: Vec<Hole>,
}

/// Planner-only baseline for one rear-loaded exponential horn. No cabinet input
/// is accepted, so this planner cannot make a cabinet-fit assessment.
struct HornPlan {
    fs_hz: f64,
    sd_cm2: f64,
    fc_hz: f64,
    throat_area_m2: f64,
    flare_constant_per_m: f64,
    mouth_area_m2: f64,
    length_m: f64,
    warnings: Vec<String>,
}

impl EntryGuest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        if entry == "horn" {
            let p: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
            let plan = horn_plan(&p).map_err(|e| invalid(e.field, e.reason))?;
            // A read-only entry deliberately has no commands::run calls.
            return Ok(plan.reply().to_string());
        }
        if entry != "cabinet" {
            return Err(invalid("entry", format!("okänd entry `{entry}`")));
        }
        let p: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        let plan = plan(&p).map_err(|e| invalid(e.field, e.reason))?;

        let box_args = json!({
            "length": plan.input.width_mm,
            "width": plan.input.depth_mm,
            "height": plan.input.height_mm,
            "corner": [0.0, 0.0, 0.0],
            "operation": "new",
            "body_name": BODY_NAME,
        });
        commands::run("solid.box", &box_args.to_string())?;

        let shell_args = json!({
            "faces": [],
            "thickness": plan.input.thickness_mm,
            "direction": "inside",
            "body": BODY_NAME,
        });
        commands::run("solid.shell", &shell_args.to_string())?;

        // Hål genom främre baffeln (y = 0..t): cylindern går från y = -1 till y = t + 1.
        let cut_height = plan.input.thickness_mm + 2.0;
        let cut = |hole: &Hole, diameter: f64| -> Result<(), PluginError> {
            let args = json!({
                "diameter": diameter,
                "height": cut_height,
                "base": [hole.x_mm, -1.0, hole.z_mm],
                "axis": "Y",
                "operation": "cut",
            });
            commands::run("solid.cylinder", &args.to_string()).map(|_| ())
        };
        for hole in &plan.driver_holes {
            cut(hole, plan.input.cutout_mm)?;
        }
        if let Some(v) = &plan.vented {
            for hole in &plan.port_holes {
                cut(hole, v.port.diameter_mm)?;
            }
        }

        commands::run("view.fit", "{}")?;
        Ok(plan.reply().to_string())
    }
}

impl DialogGuest for Plugin {
    fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
        if entry == "horn" {
            let v: Value = serde_json::from_str(&values).map_err(|e| invalid("values", e))?;
            let patch = match horn_plan(&v) {
                Ok(plan) => plan.hook_reply(),
                Err(e) => {
                    let mut m = Map::new();
                    m.insert(e.field.to_string(), json!({"hint": e.reason}));
                    Value::Object(m)
                }
            };
            return Ok(patch.to_string());
        }
        if entry != "cabinet" {
            return Err(invalid("entry", format!("okänd entry `{entry}`")));
        }
        let v: Value = serde_json::from_str(&values).map_err(|e| invalid("values", e))?;
        let patch = match plan(&v) {
            Ok(plan) => hook_reply(&plan),
            Err(e) => {
                let mut m = Map::new();
                m.insert(e.field.to_string(), json!({"hint": e.reason}));
                Value::Object(m)
            }
        };
        Ok(patch.to_string())
    }
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

fn f64_field(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn horn_plan(v: &Value) -> Result<HornPlan, FieldError> {
    let fs_hz = f64_field(v, "fs_hz", 45.0);
    let sd_cm2 = f64_field(v, "sd_cm2", 220.0);
    let target_fc_hz = f64_field(v, "target_fc_hz", 0.0);
    if !fs_hz.is_finite() || fs_hz <= 0.0 {
        return Err(FieldError::new("fs_hz", "fs_hz måste vara ett ändligt tal större än 0."));
    }
    if !sd_cm2.is_finite() || sd_cm2 <= 0.0 {
        return Err(FieldError::new("sd_cm2", "sd_cm2 måste vara ett ändligt tal större än 0."));
    }
    if !target_fc_hz.is_finite() || target_fc_hz < 0.0 {
        return Err(FieldError::new(
            "target_fc_hz",
            "target_fc_hz måste vara 0 (använd Fs) eller ett positivt tal.",
        ));
    }

    let fc_hz = if target_fc_hz == 0.0 { fs_hz } else { target_fc_hz };
    let throat_area_m2 = sd_cm2 / 10_000.0;
    let flare_constant_per_m = horn_flare_constant_per_m(fc_hz);
    let mouth_area_m2 = horn_mouth_area_m2(fc_hz);
    let length_m = horn_length_m(fc_hz, throat_area_m2);
    if !flare_constant_per_m.is_finite() || !mouth_area_m2.is_finite() || !length_m.is_finite() {
        return Err(FieldError::new(
            "geometry",
            "Horngeometrin kunde inte beräknas med dessa värden.",
        ));
    }
    if length_m <= 0.0 {
        return Err(FieldError::new(
            "sd_cm2",
            "Mynningarean måste vara större än halsarean (Sd) för ett expanderande horn. Välj lägre Fc eller mindre Sd.",
        ));
    }

    let mut warnings = Vec::new();
    if mouth_area_m2 > HORN_MOUTH_AREA_WARNING_M2 {
        warnings.push(format!(
            "Storleksvarning: mynningarean {} m² är mycket stor för full space.",
            sv(mouth_area_m2, 2)
        ));
    }
    if length_m > HORN_LENGTH_WARNING_M {
        warnings.push(format!(
            "Storleksvarning: hornlängden {} mm är mycket lång.",
            sv(length_m * 1000.0, 0)
        ));
    }
    Ok(HornPlan {
        fs_hz,
        sd_cm2,
        fc_hz,
        throat_area_m2,
        flare_constant_per_m,
        mouth_area_m2,
        length_m,
        warnings,
    })
}

impl HornPlan {
    fn summary(&self) -> String {
        let mut text = format!(
            "Bakladdat exponentialhorn – geometriskt akustikestimat (inte validerad simulering): mål-Fc {} Hz (Fs {} Hz), halsarea Sd {} cm²; flare {} 1/m, mynningarea {} m², hornlängd {} mm. Ingen CAD, kabinettplatsbedömning eller SPL-/F3-respons.",
            sv(self.fc_hz, 1),
            sv(self.fs_hz, 1),
            sv(self.sd_cm2, 1),
            sv(self.flare_constant_per_m, 3),
            sv(self.mouth_area_m2, 3),
            sv(self.length_m * 1000.0, 1)
        );
        for warning in &self.warnings {
            text.push('\n');
            text.push_str(warning);
        }
        text
    }

    fn reply(&self) -> Value {
        json!({
            "type": "horn",
            "model": "rear_loaded_exponential",
            "fc_hz": r(self.fc_hz, 2),
            "fs_hz": r(self.fs_hz, 2),
            "sd_cm2": r(self.sd_cm2, 2),
            "throat_area_m2": r(self.throat_area_m2, 6),
            "flare_constant_per_m": r(self.flare_constant_per_m, 6),
            "mouth_area_m2": r(self.mouth_area_m2, 6),
            "length_m": r(self.length_m, 6),
            "length_mm": r(self.length_m * 1000.0, 2),
            "warnings": self.warnings,
            "summary": self.summary(),
        })
    }

    fn hook_reply(&self) -> Value {
        json!({"target_fc_hz": {"hint": self.summary()}})
    }
}

fn int_field(v: &Value, key: &str, default: i64) -> i64 {
    v.get(key)
        .and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64)))
        .unwrap_or(default)
}

fn parse_input(v: &Value) -> Result<Input, FieldError> {
    let mut i = Input::default();
    i.box_type = match v.get("box_type").and_then(Value::as_str).unwrap_or("vented") {
        "sealed" => BoxType::Sealed,
        "vented" => BoxType::Vented,
        _ => return Err(FieldError::new("box_type", "Välj sluten låda eller basreflex.")),
    };
    i.material = match v.get("material").and_then(Value::as_str).unwrap_or("mdf") {
        "mdf" => "mdf".into(),
        "plywood" => "plywood".into(),
        "custom" => "custom".into(),
        _ => return Err(FieldError::new("material", "Välj MDF, plywood eller eget material.")),
    };
    i.thickness_mm = match i.material.as_str() {
        "mdf" => MDF_THICKNESS_MM,
        "plywood" => PLYWOOD_THICKNESS_MM,
        _ => f64_field(v, "thickness", MDF_THICKNESS_MM),
    };
    i.width_mm = f64_field(v, "width", i.width_mm);
    i.height_mm = f64_field(v, "height", i.height_mm);
    i.depth_mm = f64_field(v, "depth", i.depth_mm);
    i.driver_count = int_field(v, "driver_count", i.driver_count as i64).clamp(0, 1000) as u32;
    i.fs_hz = f64_field(v, "fs", i.fs_hz);
    i.qts = f64_field(v, "qts", i.qts);
    i.vas_l = f64_field(v, "vas", i.vas_l);
    i.sd_cm2 = f64_field(v, "sd", i.sd_cm2);
    i.cutout_mm = f64_field(v, "cutout", i.cutout_mm);
    i.manual_port = match v.get("port_mode").and_then(Value::as_str).unwrap_or("auto") {
        "auto" => false,
        "manual" => true,
        _ => return Err(FieldError::new("port_mode", "Välj automatisk eller manuell portdimension.")),
    };
    i.port_count = int_field(v, "port_count", i.port_count as i64).clamp(0, 1000) as u32;
    i.port_diameter_mm = f64_field(v, "port_diameter", i.port_diameter_mm);
    Ok(i)
}

fn check_range(
    field: &'static str,
    name: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), FieldError> {
    if value.is_finite() && value >= min && value <= max {
        Ok(())
    } else {
        Err(FieldError::new(
            field,
            format!("{name} måste vara mellan {} och {}.", sv(min, 2), sv(max, 2)),
        ))
    }
}

fn validate(i: &Input) -> Result<(), FieldError> {
    check_range("width", "Bredd", i.width_mm, 60.0, 2000.0)?;
    check_range("height", "Höjd", i.height_mm, 100.0, 3000.0)?;
    check_range("depth", "Djup", i.depth_mm, 60.0, 2000.0)?;
    if i.material == "custom" {
        check_range("thickness", "Godstjocklek", i.thickness_mm, 6.0, 60.0)?;
    }
    if !(1..=8).contains(&i.driver_count) {
        return Err(FieldError::new("driver_count", "Antal element måste vara mellan 1 och 8."));
    }
    check_range("fs", "Fs", i.fs_hz, 5.0, 500.0)?;
    check_range("qts", "Qts", i.qts, 0.1, 1.5)?;
    check_range("vas", "Vas", i.vas_l, 0.5, 1000.0)?;
    check_range("sd", "Sd", i.sd_cm2, 5.0, 2200.0)?;
    check_range("cutout", "Håldiameter", i.cutout_mm, 20.0, 1000.0)?;
    if i.box_type == BoxType::Vented && i.manual_port {
        if !(1..=4).contains(&i.port_count) {
            return Err(FieldError::new("port_count", "Antal portar måste vara mellan 1 och 4."));
        }
        check_range(
            "port_diameter",
            "Portdiameter",
            i.port_diameter_mm,
            MIN_PORT_DIAMETER_MM,
            MAX_MANUAL_PORT_DIAMETER_MM,
        )?;
    }
    Ok(())
}

/// Automatisk portdiameter för ett rör: 0,35·d_eff, kapad så att porten ryms i baffelbredden
/// och i lådans djup.
fn auto_port_diameter_mm(
    net_l: f64,
    fb_hz: f64,
    inner_w_mm: f64,
    inner_d_mm: f64,
    d_eff_mm: f64,
) -> Result<f64, FieldError> {
    let depth_avail_mm = inner_d_mm - BACK_CLEARANCE_MM;
    if depth_avail_mm <= 0.0 {
        return Err(FieldError::new(
            "depth",
            format!(
                "Lådan är för grund för en basreflexport: invändigt djup {} mm lämnar inget utrymme åt porten. Öka djupet eller välj sluten låda.",
                sv(inner_d_mm, 1)
            ),
        ));
    }
    let d_baffle_max = (inner_w_mm - 2.0 * EDGE_MM).floor();
    if d_baffle_max < MIN_PORT_DIAMETER_MM {
        return Err(FieldError::new(
            "width",
            format!(
                "Baffeln är för smal för en port: invändig bredd {} mm ger minst {} mm portdiameter. Öka bredden eller välj sluten låda.",
                sv(inner_w_mm, 1),
                sv(MIN_PORT_DIAMETER_MM, 0)
            ),
        ));
    }
    let target = (AUTO_PORT_DIAMETER_RATIO * d_eff_mm)
        .round()
        .clamp(MIN_PORT_DIAMETER_MM, d_baffle_max);
    let length_mm = port_length_m(net_l / 1000.0, fb_hz, target / 1000.0, 1) * 1000.0;
    if length_mm <= depth_avail_mm {
        return Ok(target);
    }
    let fit = max_port_diameter_for_depth(depth_avail_mm / 1000.0, net_l / 1000.0, fb_hz) * 1000.0;
    let reduced = fit.floor().min(d_baffle_max);
    if reduced < MIN_PORT_DIAMETER_MM {
        return Err(FieldError::new(
            "depth",
            format!(
                "Porten får inte plats i djupet: även en Ø{} mm port blir längre än de {} mm som får plats. Öka djupet eller välj sluten låda.",
                sv(MIN_PORT_DIAMETER_MM, 0),
                sv(depth_avail_mm, 0)
            ),
        ));
    }
    Ok(reduced)
}

fn plan(v: &Value) -> Result<Plan, FieldError> {
    let input = parse_input(v)?;
    validate(&input)?;

    let t = input.thickness_mm;
    let inner_w = input.width_mm - 2.0 * t;
    let inner_h = input.height_mm - 2.0 * t;
    let inner_d = input.depth_mm - 2.0 * t;
    if inner_w <= 0.0 {
        return Err(FieldError::new(
            "width",
            format!(
                "Godstjockleken {} mm är för stor för bredden {} mm.",
                sv(t, 1),
                sv(input.width_mm, 1)
            ),
        ));
    }
    if inner_h <= 0.0 {
        return Err(FieldError::new(
            "height",
            format!(
                "Godstjockleken {} mm är för stor för höjden {} mm.",
                sv(t, 1),
                sv(input.height_mm, 1)
            ),
        ));
    }
    if inner_d <= 0.0 {
        return Err(FieldError::new(
            "depth",
            format!(
                "Godstjockleken {} mm är för stor för djupet {} mm.",
                sv(t, 1),
                sv(input.depth_mm, 1)
            ),
        ));
    }

    let n = input.driver_count;
    let gross_mm3 = inner_w * inner_h * inner_d;
    let displacement_mm3 = n as f64 * driver_displacement_mm3(input.cutout_mm);
    let net_mm3 = gross_mm3 - displacement_mm3;
    if net_mm3 <= 0.0 {
        return Err(FieldError::new(
            "depth",
            "Elementen tränger undan mer volym än lådan rymmer. Gör lådan större eller minska antalet element.",
        ));
    }
    let gross_internal_l = gross_mm3 / 1e6;
    let net_volume_l = net_mm3 / 1e6;
    let net_m3 = net_volume_l / 1000.0;

    let sd_eff_cm2 = input.sd_cm2 * n as f64;
    let vas_eff_l = input.vas_l * n as f64;
    let d_eff_mm = (4.0 * sd_eff_cm2 * 100.0 / PI).sqrt();
    let alpha = vas_eff_l / net_volume_l;

    let sealed_r = sealed(input.qts, alpha);
    let sealed_peak = sealed_peak_db(input.qts, alpha);

    let x_center = input.width_mm / 2.0;
    let need_w = input.cutout_mm + 2.0 * EDGE_MM;
    if need_w > inner_w {
        return Err(FieldError::new(
            "width",
            format!(
                "Baffeln är för smal för elementets hål: Ø{} mm med marginal kräver {} mm invändig bredd, men lådan har {} mm. Öka bredden eller minska håldiametern.",
                sv(input.cutout_mm, 1),
                sv(need_w, 1),
                sv(inner_w, 1)
            ),
        ));
    }

    let mut driver_holes = Vec::new();
    let mut port_holes = Vec::new();
    let mut vented = None;

    match input.box_type {
        BoxType::Sealed => {
            let total = n as f64 * input.cutout_mm + (n as f64 - 1.0) * GAP_MM;
            if total + 2.0 * EDGE_MM > inner_h {
                return Err(FieldError::new(
                    "height",
                    format!(
                        "Elementen får inte plats på baffeln: {} × Ø{} mm kräver {} mm invändig höjd, men lådan har {} mm. Öka höjden eller minska antalet element.",
                        n,
                        sv(input.cutout_mm, 1),
                        sv(total + 2.0 * EDGE_MM, 1),
                        sv(inner_h, 1)
                    ),
                ));
            }
            let start = (inner_h - total) / 2.0;
            for k in 0..n {
                driver_holes.push(Hole {
                    x_mm: x_center,
                    z_mm: t + start + input.cutout_mm / 2.0 + k as f64 * (input.cutout_mm + GAP_MM),
                });
            }
        }
        BoxType::Vented => {
            let h_rel = vented_optimal_h(input.qts, alpha, RIPPLE_DB).ok_or_else(|| {
                FieldError::new(
                    "box_type",
                    format!(
                        "Lådan är för liten för basreflex med detta element: en sluten låda skulle få Qtc {} och puckel {} dB (gräns {} dB). Öka lådans volym eller välj sluten låda.",
                        sv(sealed_r.qtc, 2),
                        sv(sealed_peak, 2),
                        sv(RIPPLE_DB, 1)
                    ),
                )
            })?;
            let fb_hz = h_rel * input.fs_hz;
            let suggested_diameter_mm =
                auto_port_diameter_mm(net_volume_l, fb_hz, inner_w, inner_d, d_eff_mm)?;

            let (count, diameter_mm) = if input.manual_port {
                let count = input.port_count;
                let dm = input.port_diameter_mm;
                let row_w = count as f64 * dm + (count as f64 - 1.0) * GAP_MM;
                if row_w + 2.0 * EDGE_MM > inner_w {
                    return Err(FieldError::new(
                        "port_diameter",
                        format!(
                            "Portarna får inte plats sida vid sida på baffeln: {} × Ø{} mm kräver {} mm invändig bredd, men lådan har {} mm. Minska portdiametern, antalet portar eller välj automatisk portdimension.",
                            count,
                            sv(dm, 1),
                            sv(row_w + 2.0 * EDGE_MM, 1),
                            sv(inner_w, 1)
                        ),
                    ));
                }
                (count, dm)
            } else {
                (1, suggested_diameter_mm)
            };

            let length_m = port_length_m(net_m3, fb_hz, diameter_mm / 1000.0, count);
            if !(length_m > 0.0) {
                return Err(FieldError::new(
                    if input.manual_port { "port_diameter" } else { "width" },
                    if input.manual_port {
                        format!(
                            "Med {} × Ø{} mm blir porten {} mm lång vid Fb {} Hz – porten är för liten för avstämningen. Öka portdiametern eller antalet portar.",
                            count,
                            sv(diameter_mm, 1),
                            sv(length_m * 1000.0, 1),
                            sv(fb_hz, 1)
                        )
                    } else {
                        "Porten blir för kort (negativ längd) med den diameter baffeln tillåter. Öka bredden eller välj sluten låda.".to_string()
                    },
                ));
            }
            let depth_avail_mm = inner_d - BACK_CLEARANCE_MM;
            if length_m * 1000.0 > depth_avail_mm {
                return Err(FieldError::new(
                    "depth",
                    format!(
                        "Porten blir {} mm lång men får bara plats {} mm i djupet. Öka djupet, minska portdiametern eller antalet portar, eller välj automatisk portdimension.",
                        sv(length_m * 1000.0, 0),
                        sv(depth_avail_mm, 0)
                    ),
                ));
            }
            let area_ratio = port_area_ratio(diameter_mm / 1000.0, count, sd_eff_cm2 / 10_000.0);

            let total = diameter_mm + GAP_MM + n as f64 * input.cutout_mm + (n as f64 - 1.0) * GAP_MM;
            if total + 2.0 * EDGE_MM > inner_h {
                return Err(FieldError::new(
                    "height",
                    format!(
                        "Element och port får inte plats på baffeln: {} × Ø{} mm och port Ø{} mm kräver {} mm invändig höjd, men lådan har {} mm. Öka höjden, minska antalet element eller portdiametern.",
                        n,
                        sv(input.cutout_mm, 1),
                        sv(diameter_mm, 1),
                        sv(total + 2.0 * EDGE_MM, 1),
                        sv(inner_h, 1)
                    ),
                ));
            }
            let start = (inner_h - total) / 2.0;
            let port_z = t + start + diameter_mm / 2.0;
            for k in 0..count {
                port_holes.push(Hole {
                    x_mm: x_center + (k as f64 - (count as f64 - 1.0) / 2.0) * (diameter_mm + GAP_MM),
                    z_mm: port_z,
                });
            }
            let drivers_bottom = t + start + diameter_mm + GAP_MM + input.cutout_mm / 2.0;
            for k in 0..n {
                driver_holes.push(Hole {
                    x_mm: x_center,
                    z_mm: drivers_bottom + k as f64 * (input.cutout_mm + GAP_MM),
                });
            }

            let f3_hz = input.fs_hz * vented_f3_ratio(input.qts, alpha, h_rel);
            let peak_db = vented_peak_db(input.qts, alpha, h_rel);
            vented = Some(VentedPlan {
                fb_hz,
                f3_hz,
                peak_db,
                port: PortPlan {
                    count,
                    diameter_mm,
                    length_mm: length_m * 1000.0,
                    area_ratio,
                    depth_avail_mm,
                },
                suggested_diameter_mm,
            });
        }
    }

    Ok(Plan {
        gross_internal_l,
        net_volume_l,
        sd_eff_cm2,
        vas_eff_l,
        sealed_qtc: sealed_r.qtc,
        sealed_fc_hz: input.fs_hz * sealed_r.fc_ratio,
        sealed_f3_hz: input.fs_hz * sealed_r.f3_ratio,
        sealed_peak_db: sealed_peak,
        vented,
        driver_holes,
        port_holes,
        input,
    })
}

impl Plan {
    fn reply(&self) -> Value {
        let i = &self.input;
        let holes = |holes: &[Hole]| -> Vec<Value> {
            holes.iter().map(|h| json!([r(h.x_mm, 2), r(h.z_mm, 2)])).collect()
        };
        let vented = match &self.vented {
            Some(v) => json!({
                "fb_hz": r(v.fb_hz, 2),
                "f3_hz": r(v.f3_hz, 2),
                "peak_db": r(v.peak_db, 3),
                "port": {
                    "count": v.port.count,
                    "diameter_mm": r(v.port.diameter_mm, 2),
                    "length_mm": r(v.port.length_mm, 2),
                    "area_ratio": r(v.port.area_ratio, 4),
                    "depth_avail_mm": r(v.port.depth_avail_mm, 2),
                },
            }),
            None => Value::Null,
        };
        json!({
            "box": {
                "width_mm": r(i.width_mm, 2),
                "height_mm": r(i.height_mm, 2),
                "depth_mm": r(i.depth_mm, 2),
                "thickness_mm": r(i.thickness_mm, 2),
                "material": i.material,
            },
            "type": if i.box_type == BoxType::Vented { "vented" } else { "sealed" },
            "volume": {"gross_l": r(self.gross_internal_l, 3), "net_l": r(self.net_volume_l, 3)},
            "driver": {
                "count": i.driver_count,
                "fs_hz": r(i.fs_hz, 2),
                "qts": r(i.qts, 3),
                "vas_eff_l": r(self.vas_eff_l, 2),
                "sd_eff_cm2": r(self.sd_eff_cm2, 2),
                "cutout_mm": r(i.cutout_mm, 2),
            },
            "sealed": {
                "qtc": r(self.sealed_qtc, 4),
                "fc_hz": r(self.sealed_fc_hz, 2),
                "f3_hz": r(self.sealed_f3_hz, 2),
                "peak_db": r(self.sealed_peak_db, 3),
            },
            "vented": vented,
            "holes": {"drivers": holes(&self.driver_holes), "ports": holes(&self.port_holes)},
        })
    }
}

fn hook_reply(plan: &Plan) -> Value {
    let mut m = Map::new();
    let i = &plan.input;
    let summary = match &plan.vented {
        Some(v) => format!(
            "Basreflex: avstämning Fb {} Hz · −3 dB vid {} Hz · puckel {} dB",
            sv(v.fb_hz, 1),
            sv(v.f3_hz, 1),
            sv(v.peak_db, 2)
        ),
        None => format!(
            "Sluten låda: Qtc {} · Fc {} Hz · −3 dB vid {} Hz · puckel {} dB",
            sv(plan.sealed_qtc, 2),
            sv(plan.sealed_fc_hz, 1),
            sv(plan.sealed_f3_hz, 1),
            sv(plan.sealed_peak_db, 2)
        ),
    };
    m.insert("box_type".into(), json!({"hint": summary}));
    let material = match i.material.as_str() {
        "mdf" => "MDF",
        "plywood" => "Plywood",
        _ => "Eget material",
    };
    m.insert(
        "material".into(),
        json!({"hint": format!(
            "{} mm {} · invändig volym {} L · netto {} L efter element",
            sv(i.thickness_mm, 1),
            material,
            sv(plan.gross_internal_l, 1),
            sv(plan.net_volume_l, 1)
        )}),
    );
    m.insert(
        "driver_count".into(),
        json!({"hint": format!(
            "Tillsammans: Sd {} cm² · Vas {} L · Fs och Qts oförändrade",
            sv(plan.sd_eff_cm2, 1),
            sv(plan.vas_eff_l, 1)
        )}),
    );
    if let Some(v) = &plan.vented {
        let p = &v.port;
        let mut text = format!(
            "Port: {} × Ø{} mm · längd {} mm · får plats ({} mm tillgängligt) · portarea {} % av Sd",
            p.count,
            sv(p.diameter_mm, 1),
            sv(p.length_mm, 0),
            sv(p.depth_avail_mm, 0),
            sv(p.area_ratio * 100.0, 1)
        );
        if p.area_ratio < MIN_PORT_AREA_RATIO {
            text.push_str(" · OBS liten portarea, risk för blåsljud");
        }
        m.insert("port_mode".into(), json!({"hint": text}));
        m.insert("port_count".into(), json!({"default": 1}));
        m.insert(
            "port_diameter".into(),
            json!({"default": v.suggested_diameter_mm.clamp(MIN_PORT_DIAMETER_MM, MAX_MANUAL_PORT_DIAMETER_MM)}),
        );
    }
    Value::Object(m)
}

/// Formaterar tal med svenskt decimalkomma och utan onödiga slutnollor.
fn sv(x: f64, decimals: usize) -> String {
    let mut s = format!("{:.*}", decimals, x);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s.replace('.', ",")
}

fn r(x: f64, decimals: i32) -> f64 {
    let m = 10f64.powi(decimals);
    (x * m).round() / m
}

struct Plugin;

export!(Plugin);

#[cfg(test)]
mod tests {
    use super::*;

    fn hint_len(v: &Value) -> usize {
        v.get("hint").and_then(Value::as_str).map_or(0, str::len)
    }

    #[test]
    fn default_vented_plan_matches_hand_calc() {
        let p = plan(&json!({})).unwrap();
        // 204 × 384 × 264 mm = 20,681 L; elementvolym 0,995 L → netto 19,686 L.
        assert!((p.gross_internal_l - 20.681).abs() < 1e-3, "gross = {}", p.gross_internal_l);
        assert!((p.net_volume_l - 19.686).abs() < 1e-3, "net = {}", p.net_volume_l);
        let v = p.vented.as_ref().unwrap();
        assert!((v.fb_hz - 33.50).abs() < 0.02, "fb = {}", v.fb_hz);
        assert!((v.f3_hz - 64.69).abs() < 0.05, "f3 = {}", v.f3_hz);
        assert!(v.peak_db <= RIPPLE_DB + 1e-9 && v.peak_db > RIPPLE_DB - 0.02);
        // 0,35·d_eff = 59 mm kapas till 52 mm för att rymmas i djupet (254 mm tillgängligt).
        assert_eq!(v.port.count, 1);
        assert_eq!(v.port.diameter_mm, 52.0);
        assert!((v.port.length_mm - 249.5).abs() < 1.0, "L = {}", v.port.length_mm);
        assert!(v.port.length_mm <= v.port.depth_avail_mm);
        assert_eq!(v.port.depth_avail_mm, 254.0);
        // Centrerad port under elementet.
        assert_eq!(p.port_holes.len(), 1);
        assert_eq!(p.port_holes[0].x_mm, 120.0);
        assert!((p.port_holes[0].z_mm - 110.0).abs() < 1e-9, "z = {}", p.port_holes[0].z_mm);
        assert_eq!(p.driver_holes.len(), 1);
        assert!((p.driver_holes[0].z_mm - 243.5).abs() < 1e-9, "z = {}", p.driver_holes[0].z_mm);
    }

    #[test]
    fn sealed_plan_has_no_port_and_centred_driver() {
        let p = plan(&json!({"box_type": "sealed"})).unwrap();
        assert!(p.vented.is_none());
        assert!(p.port_holes.is_empty());
        assert!((p.sealed_qtc - 0.7613).abs() < 1e-3, "qtc = {}", p.sealed_qtc);
        assert!((p.sealed_fc_hz - 81.57).abs() < 0.1, "fc = {}", p.sealed_fc_hz);
        assert!((p.sealed_f3_hz - 76.17).abs() < 0.1, "f3 = {}", p.sealed_f3_hz);
        assert_eq!(p.driver_holes.len(), 1);
        assert!((p.driver_holes[0].z_mm - 210.0).abs() < 1e-9, "z = {}", p.driver_holes[0].z_mm);
        let reply = p.reply();
        assert_eq!(reply["type"], "sealed");
        assert!(reply["vented"].is_null());
    }

    #[test]
    fn two_drivers_scale_sd_vas_and_use_plywood_thickness() {
        let p = plan(&json!({
            "box_type": "sealed", "width": 300, "height": 700, "depth": 320,
            "material": "plywood", "driver_count": 2, "sd": 200, "vas": 40, "cutout": 185,
        }))
        .unwrap();
        assert_eq!(p.input.thickness_mm, 15.0);
        assert_eq!(p.sd_eff_cm2, 400.0);
        assert_eq!(p.vas_eff_l, 80.0);
        assert_eq!(p.driver_holes.len(), 2);
        // Invändigt 270 × 670 × 290 mm.
        assert!((p.gross_internal_l - 52.461).abs() < 1e-3, "gross = {}", p.gross_internal_l);
        let gap = p.driver_holes[1].z_mm - p.driver_holes[0].z_mm;
        assert!((gap - (185.0 + GAP_MM)).abs() < 1e-9, "gap = {gap}");
    }

    #[test]
    fn manual_multi_port_lays_out_side_by_side() {
        let p = plan(&json!({"depth": 340, "port_mode": "manual", "port_count": 2, "port_diameter": 40})).unwrap();
        let v = p.vented.as_ref().unwrap();
        assert_eq!(v.port.count, 2);
        assert_eq!(v.port.diameter_mm, 40.0);
        // L = c²·2·Sp/(ωb²·Vb) − 0,732·d.
        let expect_l = port_length_m(p.net_volume_l / 1000.0, v.fb_hz, 0.040, 2) * 1000.0;
        assert!((v.port.length_mm - expect_l).abs() < 1e-9);
        assert_eq!(p.port_holes.len(), 2);
        assert_eq!(p.port_holes[0].x_mm, 120.0 - 27.5);
        assert_eq!(p.port_holes[1].x_mm, 120.0 + 27.5);
        assert_eq!(p.port_holes[0].z_mm, p.port_holes[1].z_mm);
    }

    #[test]
    fn custom_thickness_is_used() {
        let p = plan(&json!({"box_type": "sealed", "material": "custom", "thickness": 22, "width": 300})).unwrap();
        assert_eq!(p.input.thickness_mm, 22.0);
        assert!((p.gross_internal_l - (256.0 * 376.0 * 256.0 / 1e6)).abs() < 1e-9);
    }

    #[test]
    fn too_small_box_is_refused_for_vented() {
        let e = plan(&json!({"depth": 180})).err().unwrap();
        assert_eq!(e.field, "box_type");
        assert!(e.reason.contains("för liten för basreflex"), "{}", e.reason);
        // Samma låda fungerar som sluten.
        assert!(plan(&json!({"depth": 180, "box_type": "sealed"})).is_ok());
    }

    #[test]
    fn manual_port_checks_length_and_baffle_fit() {
        let e = plan(&json!({"port_mode": "manual", "port_diameter": 80})).err().unwrap();
        assert_eq!(e.field, "depth");
        assert!(e.reason.contains("får bara plats"), "{}", e.reason);

        let e = plan(&json!({"port_mode": "manual", "port_count": 2, "port_diameter": 90})).err().unwrap();
        assert_eq!(e.field, "port_diameter");
        assert!(e.reason.contains("sida vid sida"), "{}", e.reason);

        let e = plan(&json!({"box_type": "vented", "port_mode": "manual", "port_diameter": 25, "port_count": 1, "width": 60, "cutout": 20, "depth": 60})).err().unwrap();
        assert_eq!(e.field, "width");
    }

    #[test]
    fn narrow_or_short_box_reports_the_offending_field() {
        let e = plan(&json!({"width": 200})).err().unwrap();
        assert_eq!(e.field, "width");
        assert!(e.reason.contains("för smal för elementets hål"), "{}", e.reason);

        let e = plan(&json!({"box_type": "sealed", "height": 180})).err().unwrap();
        assert_eq!(e.field, "height");
        assert!(e.reason.contains("får inte plats på baffeln"), "{}", e.reason);

        let e = plan(&json!({"material": "custom", "thickness": 120})).err().unwrap();
        assert_eq!(e.field, "thickness");
    }

    #[test]
    fn hook_reply_keeps_hints_short_and_valid() {
        let p = plan(&json!({})).unwrap();
        let hook = hook_reply(&p);
        let box_hint = hook["box_type"]["hint"].as_str().unwrap();
        assert!(box_hint.starts_with("Basreflex: avstämning Fb 33,5 Hz"), "{box_hint}");
        assert!(hook["material"]["hint"].as_str().unwrap().contains("18 mm MDF"));
        assert!(hook["port_mode"]["hint"].as_str().unwrap().contains("1 × Ø52 mm"));
        assert_eq!(hook["port_diameter"]["default"], 52.0);
        for (_, patch) in hook.as_object().unwrap() {
            assert!(hint_len(patch) <= 1024);
        }
        let sealed_hook = hook_reply(&plan(&json!({"box_type": "sealed"})).unwrap());
        assert!(sealed_hook["box_type"]["hint"].as_str().unwrap().starts_with("Sluten låda: Qtc"));
        assert!(sealed_hook.get("port_mode").is_none());
    }

    #[test]
    fn reply_numbers_match_layout() {
        let p = plan(&json!({})).unwrap();
        let reply = p.reply();
        assert_eq!(reply["holes"]["drivers"][0], json!([120.0, 243.5]));
        assert_eq!(reply["holes"]["ports"][0], json!([120.0, 110.0]));
        assert_eq!(reply["vented"]["port"]["diameter_mm"], 52.0);
        assert_eq!(reply["volume"]["net_l"], 19.686);
    }

    #[test]
    fn horn_plan_defaults_fc_to_fs_and_warns_about_size() {
        let p = horn_plan(&json!({})).unwrap();
        assert_eq!(p.fc_hz, 45.0);
        assert_eq!(p.fs_hz, 45.0);
        assert_eq!(p.throat_area_m2, 0.022);
        assert!((p.flare_constant_per_m - 1.645368063820727).abs() < 1e-12);
        assert!((p.mouth_area_m2 - 4.641771279118718).abs() < 1e-12);
        assert!((p.length_m - 3.252651475305313).abs() < 1e-12);
        assert_eq!(p.warnings.len(), 2);
        let reply = p.reply();
        assert_eq!(reply["type"], "horn");
        assert_eq!(reply["model"], "rear_loaded_exponential");
        assert_eq!(reply["mouth_area_m2"], 4.641771);
        assert_eq!(reply["length_mm"], 3252.65);
        assert!(reply["summary"].as_str().unwrap().contains("Ingen CAD"));
        assert!(reply["summary"].as_str().unwrap().contains("SPL-/F3-respons"));
        assert!(p.hook_reply()["target_fc_hz"]["hint"]
            .as_str()
            .unwrap()
            .contains("Storleksvarning"));
    }

    #[test]
    fn horn_plan_accepts_explicit_fc() {
        let p = horn_plan(&json!({"fs_hz": 45, "sd_cm2": 220, "target_fc_hz": 100})).unwrap();
        assert_eq!(p.fc_hz, 100.0);
        assert!((p.flare_constant_per_m - 3.6563734751571713).abs() < 1e-12);
        assert!((p.mouth_area_m2 - 0.9399586840215401).abs() < 1e-12);
        assert!((p.length_m - 1.0269173795518218).abs() < 1e-12);
        assert_eq!(p.warnings.len(), 1);
        assert!(p.warnings[0].contains("hornlängden"));
    }

    #[test]
    fn horn_plan_rejects_invalid_and_non_expanding_geometry() {
        for (values, field) in [
            (json!({"fs_hz": 0}), "fs_hz"),
            (json!({"sd_cm2": 0}), "sd_cm2"),
            (json!({"target_fc_hz": -1}), "target_fc_hz"),
            (json!({"fs_hz": 100, "sd_cm2": 10000, "target_fc_hz": 100}), "sd_cm2"),
        ] {
            let e = horn_plan(&values).err().unwrap();
            assert_eq!(e.field, field, "{}", e.reason);
        }
        let e = horn_plan(&json!({"fs_hz": 100, "sd_cm2": 10000, "target_fc_hz": 100})).err().unwrap();
        assert!(e.reason.contains("expanderande horn"), "{}", e.reason);
    }
}
