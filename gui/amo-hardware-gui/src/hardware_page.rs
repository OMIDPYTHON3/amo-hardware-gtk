//! Hardware overview page: renders the native `Inventory` by category.

use amo_hardware::models::inventory::Inventory;
use amo_hardware::models::metric::Metric;
use gtk::prelude::*;

/// Scrollable hardware overview.
pub struct HardwarePage {
    root: gtk::ScrolledWindow,
    content: gtk::Box,
}

impl HardwarePage {
    /// Build an empty page.
    pub fn new() -> Self {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.add_css_class("amo-page");
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);
        let root = gtk::ScrolledWindow::new();
        root.set_vexpand(true);
        root.set_hexpand(true);
        root.set_child(Some(&content));
        HardwarePage { root, content }
    }

    /// Root widget.
    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    /// Replace the content with the given inventory.
    pub fn set_inventory(&self, inventory: &Inventory) {
        while let Some(child) = self.content.first_child() {
            child.unparent();
        }
        let sys = &inventory.system;
        self.section(
            "System",
            &[
                (
                    "Operating system".to_string(),
                    opt(&sys.os_pretty_name).or_else(|| opt(&sys.os_name)),
                ),
                ("Kernel".to_string(), opt(&sys.kernel_version)),
                ("Architecture".to_string(), Some(sys.architecture.clone())),
                ("Hostname".to_string(), opt(&sys.hostname)),
                ("Model".to_string(), opt(&sys.system_model)),
                ("SoC".to_string(), opt(&sys.soc)),
                ("Virtualization".to_string(), opt(&sys.virtualization)),
                ("Container".to_string(), opt(&sys.container)),
                ("Uptime".to_string(), Some(metric(&sys.uptime))),
            ],
        );
        let cpu = &inventory.cpu;
        let mut cpu_rows: Vec<(String, Option<String>)> = vec![
            ("Vendor".to_string(), opt(&cpu.vendor)),
            ("Model".to_string(), opt(&cpu.model)),
            ("Architecture".to_string(), Some(cpu.architecture.clone())),
            (
                "Cores".to_string(),
                cpu.physical_cores.map(|v| v.to_string()),
            ),
            (
                "Threads".to_string(),
                cpu.logical_threads.map(|v| v.to_string()),
            ),
            ("Sockets".to_string(), cpu.sockets.map(|v| v.to_string())),
            ("Microcode".to_string(), opt(&cpu.microcode)),
            ("Min frequency".to_string(), Some(metric(&cpu.min_freq))),
            ("Max frequency".to_string(), Some(metric(&cpu.max_freq))),
            (
                "Flags".to_string(),
                Some(format!("{} ISA features", cpu.flags.len())),
            ),
        ];
        for cache in &cpu.caches {
            cpu_rows.push((
                format!("L{} {}", cache.level, cache.kind),
                Some(metric(&cache.size)),
            ));
        }
        for node in &cpu.numa_nodes {
            cpu_rows.push((
                format!("NUMA {}", node.id),
                Some(format!(
                    "cpus {:?}, memory {}",
                    node.cpus,
                    metric(&node.memory_total)
                )),
            ));
        }
        self.section("CPU", &cpu_rows);

        let mem = &inventory.memory;
        let mut mem_rows: Vec<(String, Option<String>)> = vec![
            ("Total".to_string(), Some(metric(&mem.total))),
            ("Type".to_string(), opt(&mem.memory_type)),
            ("Error correction".to_string(), opt(&mem.error_correction)),
            ("Swap".to_string(), Some(metric(&mem.swap_total))),
        ];
        for module in &mem.modules {
            mem_rows.push((
                format!(
                    "{} {}",
                    module.locator.clone().unwrap_or_else(|| "DIMM".into()),
                    module.manufacturer.clone().unwrap_or_default()
                ),
                Some(format!(
                    "{} {} {}",
                    metric(&module.size),
                    module.memory_type.clone().unwrap_or_default(),
                    metric(&module.speed)
                )),
            ));
        }
        self.section("Memory", &mem_rows);

        if !inventory.gpus.is_empty() {
            let rows: Vec<(String, String)> = inventory
                .gpus
                .iter()
                .map(|g| {
                    (
                        g.model.clone().unwrap_or_else(|| g.id.clone()),
                        format!(
                            "{} | driver {} | VRAM {} | backends {}",
                            g.vendor.display_name(),
                            g.driver.clone().unwrap_or_else(|| "-".into()),
                            metric(&g.vram_total),
                            g.backends.join(", ")
                        ),
                    )
                })
                .collect();
            self.section_owned("GPUs", &rows);
        }

        if !inventory.storage.devices.is_empty() {
            let rows: Vec<(String, String)> = inventory
                .storage
                .devices
                .iter()
                .map(|d| {
                    (
                        d.name.clone(),
                        format!(
                            "{} | {} | {} | {}",
                            d.kind.as_str(),
                            metric(&d.capacity),
                            d.model.clone().unwrap_or_else(|| "-".into()),
                            if d.smart.available {
                                format!("SMART health {}", metric(&d.smart.health))
                            } else {
                                "SMART unavailable".into()
                            }
                        ),
                    )
                })
                .collect();
            self.section_owned("Storage", &rows);
            let mounts: Vec<(String, String)> = inventory
                .storage
                .mounts
                .iter()
                .map(|m| {
                    (
                        m.mount_point.clone(),
                        format!(
                            "{} {} used {}",
                            m.fs_type,
                            metric(&m.used),
                            metric(&m.total)
                        ),
                    )
                })
                .collect();
            self.section_owned("Filesystems", &mounts);
        }

        let net = &inventory.network;
        let mut net_rows: Vec<(String, String)> = net
            .interfaces
            .iter()
            .map(|i| {
                (
                    i.name.clone(),
                    format!(
                        "{:?} | mac {} | speed {} | driver {}",
                        i.kind,
                        i.mac.clone().unwrap_or_else(|| "-".into()),
                        metric(&i.link_speed),
                        i.driver.clone().unwrap_or_else(|| "-".into())
                    ),
                )
            })
            .collect();
        for w in &net.wifi {
            net_rows.push((
                format!("wifi {}", w.name),
                format!(
                    "signal {} quality {}",
                    metric(&w.signal),
                    metric(&w.link_quality)
                ),
            ));
        }
        for b in &net.bluetooth {
            net_rows.push((
                format!("bluetooth {}", b.name),
                b.address.clone().unwrap_or_default(),
            ));
        }
        self.section_owned("Network", &net_rows);

        let mb = &inventory.motherboard;
        let mut board_rows: Vec<(String, String)> = Vec::new();
        if let Some(dmi) = &mb.dmi {
            board_rows.push((
                "Board".to_string(),
                format!(
                    "{} {}",
                    opt(&dmi.board_vendor).unwrap_or_default(),
                    opt(&dmi.board_name).unwrap_or_default()
                ),
            ));
            board_rows.push((
                "BIOS".to_string(),
                format!(
                    "{} {}",
                    opt(&dmi.bios_vendor).unwrap_or_default(),
                    opt(&dmi.bios_version).unwrap_or_default()
                ),
            ));
            board_rows.push((
                "BIOS date".to_string(),
                opt(&dmi.bios_date).unwrap_or_default(),
            ));
        }
        if let Some(chipset) = &mb.chipset {
            board_rows.push((
                "Chipset".to_string(),
                format!(
                    "{} {}",
                    opt(&chipset.vendor).unwrap_or_default(),
                    opt(&chipset.model).unwrap_or_default()
                ),
            ));
        }
        board_rows.push(("PCI devices".to_string(), mb.pci_devices.len().to_string()));
        board_rows.push(("USB devices".to_string(), mb.usb_devices.len().to_string()));
        board_rows.push(("Displays".to_string(), mb.displays.len().to_string()));
        for display in &mb.displays {
            board_rows.push((
                display.connector.clone(),
                format!(
                    "{} {} {} {}",
                    opt(&display.manufacturer).unwrap_or_default(),
                    opt(&display.model).unwrap_or_default(),
                    opt(&display.preferred_mode).unwrap_or_default(),
                    display.status.clone().unwrap_or_default()
                ),
            ));
        }
        for audio in &mb.audio_devices {
            board_rows.push((
                format!("Audio {}", audio.card),
                opt(&audio.name).unwrap_or_default(),
            ));
        }
        self.section_owned("Motherboard & buses", &board_rows);

        let sensor_rows: Vec<(String, String)> = inventory
            .sensors
            .hwmon
            .iter()
            .map(|c| {
                (
                    format!("hwmon{} {}", c.index, c.name),
                    format!("{:?} | {} inputs", c.category, c.sensors.len()),
                )
            })
            .chain(inventory.sensors.thermal_zones.iter().map(|z| {
                (
                    format!("thermal_zone{}", z.index),
                    format!(
                        "{} {}",
                        opt(&z.kind).unwrap_or_default(),
                        metric(&z.temperature)
                    ),
                )
            }))
            .collect();
        self.section_owned("Sensors", &sensor_rows);

        let power_rows: Vec<(String, String)> = inventory
            .power
            .supplies
            .iter()
            .map(|s| (s.name.clone(), format!("{:?}", s.kind)))
            .chain(
                inventory
                    .power
                    .domains
                    .iter()
                    .map(|d| (d.name.clone(), "powercap domain".to_string())),
            )
            .collect();
        self.section_owned("Power", &power_rows);

        let caps = &inventory.capabilities;
        let available: Vec<String> = caps
            .interfaces
            .iter()
            .filter(|(_, status)| status.is_available())
            .map(|(name, _)| name.clone())
            .collect();
        self.section(
            "Capabilities",
            &[
                (
                    "Elevated process".to_string(),
                    Some(caps.elevated.to_string()),
                ),
                (
                    "Elevated reads allowed".to_string(),
                    Some(caps.elevated_reads_allowed.to_string()),
                ),
                (
                    "Available interfaces".to_string(),
                    Some(available.join(", ")),
                ),
                (
                    "External tools".to_string(),
                    Some(
                        caps.external_tools
                            .iter()
                            .filter(|t| t.status.is_available())
                            .map(|t| t.tool.clone())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                ),
            ],
        );
    }

    fn section(&self, title: &str, rows: &[(String, Option<String>)]) {
        let owned: Vec<(String, String)> = rows
            .iter()
            .filter_map(|(k, v)| v.as_ref().map(|v| (k.clone(), v.clone())))
            .collect();
        self.section_owned(title, &owned);
    }

    fn section_owned(&self, title: &str, rows: &[(String, String)]) {
        let expander = gtk::Expander::new(Some(title));
        expander.set_expanded(true);
        let grid = gtk::Grid::new();
        grid.set_row_spacing(4);
        grid.set_column_spacing(16);
        grid.add_css_class("amo-kv-grid");
        for (i, (key, value)) in rows.iter().enumerate() {
            let k = gtk::Label::new(Some(key));
            k.set_xalign(0.0);
            k.add_css_class("amo-kv-key");
            let v = gtk::Label::new(Some(value));
            v.set_xalign(0.0);
            v.set_wrap(true);
            v.set_selectable(true);
            v.add_css_class("amo-kv-value");
            grid.attach(&k, 0, i as i32, 1, 1);
            grid.attach(&v, 1, i as i32, 1, 1);
        }
        if rows.is_empty() {
            let label = gtk::Label::new(Some("Not detected"));
            label.add_css_class("amo-empty");
            label.set_xalign(0.0);
            grid.attach(&label, 0, 0, 2, 1);
        }
        expander.set_child(Some(&grid));
        self.content.append(&expander);
    }
}

impl Default for HardwarePage {
    fn default() -> Self {
        Self::new()
    }
}

fn opt<T: std::fmt::Display>(value: &Option<T>) -> Option<String> {
    value.as_ref().map(|v| v.to_string())
}

fn metric<T: std::fmt::Display>(m: &Metric<T>) -> String {
    match &m.value {
        Some(v) => {
            let unit = m.unit.as_str();
            if unit.is_empty() {
                v.to_string()
            } else {
                format!("{v} {unit}")
            }
        }
        None => format!("[{}]", m.availability.as_str()),
    }
}
