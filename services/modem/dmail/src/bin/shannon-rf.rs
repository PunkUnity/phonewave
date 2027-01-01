//! shannon-rf: the radio configuration of an S5400 for the board it is on.
//!
//! The image of the Pixel 9 phones' modem comes with one RF_CFG file for each
//! kind of board, compressed, and hardware_config.json, which says which
//! board takes which. The bootloader reports the board in the device tree's
//! /chosen/plat. Stock's cbd picks the file and unpacks it before it starts
//! the modem. So does this, for the kernel's shannon driver.
//!
//! Usage: shannon-rf IMAGES OUT
//!
//! OUT/rf_cfg.bin gets the file, and OUT/rf_ids.bin the two numbers the table
//! gives with it, rfid and hwinfo, as little-endian u32. A board that is not
//! in the table, or is there twice with different answers, is an error: a
//! modem must not run on another board's radio configuration.

use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use serde::Deserialize;

const PLAT: &str = "/sys/firmware/devicetree/base/chosen/plat";

#[derive(Deserialize)]
struct Table {
    configurations: Vec<Board>,
}

#[derive(Deserialize)]
struct Board {
    platform: u32,
    product: u32,
    config_table: Vec<Entry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct Entry {
    config_file: String,
    stage: u32,
    major: u32,
    minor: u32,
    rf_sub: u32,
    rf_sku: u32,
    modem_hw: u32,
    rfid: u32,
    hwinfo: u32,
}

/// What the bootloader says of the board, 0 for what it leaves out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Plat {
    platform: u32,
    product: u32,
    stage: u32,
    major: u32,
    minor: u32,
    rf_sub: u32,
    modem_sku: u32,
    modem_hw: u32,
}

impl Plat {
    fn read(node: &Path) -> Result<Plat, String> {
        if !node.is_dir() {
            return Err(format!("{}: the bootloader named no board", node.display()));
        }
        let cell = |name: &str| {
            fs::read(node.join(name))
                .ok()
                .and_then(|v| v.try_into().ok())
                .map_or(0, u32::from_be_bytes)
        };
        Ok(Plat {
            platform: cell("platform"),
            product: cell("product"),
            stage: cell("stage"),
            major: cell("major"),
            minor: cell("minor"),
            rf_sub: cell("rf_sub"),
            modem_sku: cell("modem_sku"),
            modem_hw: cell("modem_hw"),
        })
    }

    fn is(&self, e: &Entry) -> bool {
        (e.stage, e.major, e.minor) == (self.stage, self.major, self.minor)
            && (e.rf_sub, e.rf_sku, e.modem_hw) == (self.rf_sub, self.modem_sku, self.modem_hw)
    }
}

fn pick(json: &str, plat: &Plat) -> Result<Entry, String> {
    let table: Table =
        serde_json::from_str(json).map_err(|e| format!("hardware_config.json: {e}"))?;
    let mut found = table
        .configurations
        .iter()
        .filter(|b| (b.platform, b.product) == (plat.platform, plat.product))
        .flat_map(|b| &b.config_table)
        .filter(|e| plat.is(e));
    let first = found
        .next()
        .ok_or_else(|| format!("hardware_config.json has no {plat:?}"))?;
    match found.find(|e| *e != first) {
        Some(_) => Err(format!("hardware_config.json has {plat:?} twice")),
        None => Ok(first.clone()),
    }
}

/// The entry's file, which the table names by its path on stock, in `images`:
/// as it is there, or compressed.
fn unpack(images: &Path, entry: &Entry) -> Result<Vec<u8>, String> {
    let name = Path::new(&entry.config_file)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("no file name in {:?}", entry.config_file))?;
    let plain = images.join(name);
    let data = if plain.is_file() {
        fs::read(&plain).map_err(|e| format!("{}: {e}", plain.display()))?
    } else {
        let packed = images.join(format!("{name}.gz"));
        let out = Command::new("gzip")
            .arg("-dc")
            .arg(&packed)
            .output()
            .map_err(|e| format!("gzip: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "{}: {}",
                packed.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        out.stdout
    };
    if data.is_empty() {
        return Err(format!("{name} is empty"));
    }
    Ok(data)
}

fn run(images: &Path, out: &Path, node: &Path) -> Result<String, String> {
    let plat = Plat::read(node)?;
    let table = images.join("hardware_config.json");
    let json = fs::read_to_string(&table).map_err(|e| format!("{}: {e}", table.display()))?;
    let entry = pick(&json, &plat)?;
    let data = unpack(images, &entry)?;
    let ids = [entry.rfid.to_le_bytes(), entry.hwinfo.to_le_bytes()].concat();
    for (name, bytes) in [("rf_cfg.bin", &data), ("rf_ids.bin", &ids)] {
        let path = out.join(name);
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(format!(
        "{plat:?} takes {} (rfid {}, hwinfo {}), {} bytes",
        entry.config_file,
        entry.rfid,
        entry.hwinfo,
        data.len()
    ))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [images, out] = args.as_slice() else {
        eprintln!("usage: shannon-rf IMAGES OUT");
        return ExitCode::from(2);
    };
    match run(Path::new(images), Path::new(out), Path::new(PLAT)) {
        Ok(what) => {
            println!("shannon-rf: {what}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("shannon-rf: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"configurations": [
      {"platform": 6, "product": 8, "config_table": [
        {"config_file": "/mnt/vendor/modem_img/images/default/RF_CFG_aa", "stage": 6,
         "major": 1, "minor": 0, "rf_sub": 0, "rf_sku": 1, "rfid": 224, "hwinfo": 322, "modem_hw": 0},
        {"config_file": "/mnt/vendor/modem_img/images/default/RF_CFG_bb", "stage": 6,
         "major": 1, "minor": 0, "rf_sub": 1, "rf_sku": 1, "rfid": 226, "hwinfo": 322, "modem_hw": 0}]},
      {"platform": 6, "product": 9, "config_table": [
        {"config_file": "RF_CFG_cc", "stage": 6,
         "major": 1, "minor": 0, "rf_sub": 0, "rf_sku": 1, "rfid": 326, "hwinfo": 290, "modem_hw": 0}]}]}"#;
    const BOARD: Plat = Plat {
        platform: 6,
        product: 8,
        stage: 6,
        major: 1,
        minor: 0,
        rf_sub: 1,
        modem_sku: 1,
        modem_hw: 0,
    };

    #[test]
    fn picks_this_board_only() {
        assert_eq!(pick(JSON, &BOARD).unwrap().rfid, 226);
        for other in [
            Plat {
                product: 7,
                ..BOARD
            },
            Plat { stage: 5, ..BOARD },
            Plat { minor: 1, ..BOARD },
            Plat {
                modem_sku: 3,
                ..BOARD
            },
            Plat {
                modem_hw: 1,
                ..BOARD
            },
        ] {
            assert!(pick(JSON, &other).unwrap_err().contains("has no"));
        }
    }

    #[test]
    fn refuses_two_answers() {
        let same = JSON.replace("\"product\": 9", "\"product\": 8");
        let board = Plat { rf_sub: 0, ..BOARD };
        assert!(pick(&same, &board).unwrap_err().contains("twice"));
        assert_eq!(pick(&same, &BOARD).unwrap().rfid, 226);
    }

    #[test]
    fn unpacks_and_writes_both_files() {
        let t = tempfile::tempdir().unwrap();
        let (images, out, node) = (t.path().join("i"), t.path().join("o"), t.path().join("n"));
        for d in [&images, &out, &node] {
            fs::create_dir(d).unwrap();
        }
        assert!(run(&images, &out, &t.path().join("none")).is_err());
        for (name, v) in [
            ("platform", 6u32),
            ("product", 8),
            ("stage", 6),
            ("major", 1),
        ] {
            fs::write(node.join(name), v.to_be_bytes()).unwrap();
        }
        fs::write(node.join("rf_sub"), 1u32.to_be_bytes()).unwrap();
        fs::write(node.join("modem_sku"), 1u32.to_be_bytes()).unwrap();
        fs::write(images.join("hardware_config.json"), JSON).unwrap();
        assert!(
            run(&images, &out, &node)
                .unwrap_err()
                .contains("RF_CFG_bb.gz")
        );
        assert!(!out.join("rf_ids.bin").exists());
        fs::write(images.join("RF_CFG_bb"), b"radio").unwrap();
        assert!(
            Command::new("gzip")
                .arg(images.join("RF_CFG_bb"))
                .status()
                .unwrap()
                .success()
        );
        run(&images, &out, &node).unwrap();
        assert_eq!(fs::read(out.join("rf_cfg.bin")).unwrap(), b"radio");
        assert_eq!(
            fs::read(out.join("rf_ids.bin")).unwrap(),
            [226, 0, 0, 0, 0x42, 1, 0, 0]
        );
    }
}
