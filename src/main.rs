#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backup;
mod barrier;
mod ini;
mod maps;
mod mark;
#[cfg(test)]
mod tests;
mod ui;
mod vault;

fn main() {
    if let Err(e) = launch() {
        rfd::MessageDialog::new()
            .set_title("Waypoint Vault")
            .set_level(rfd::MessageLevel::Error)
            .set_description(format!("Startup failed. {e:#}"))
            .show();
    }
}

fn launch() -> anyhow::Result<()> {
    let home = dirs::data_local_dir()
        .ok_or_else(|| anyhow::anyhow!("Cannot locate the application data directory"))?;
    let db = vault::Vault::open(home.join("WaypointVault"))?;
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Waypoint Vault  •  ARK Survival Ascended")
            .with_icon(ui::icon())
            .with_inner_size([1376., 856.])
            .with_min_inner_size([1024., 640.]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Waypoint Vault",
        opts,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, db)))),
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))
}
