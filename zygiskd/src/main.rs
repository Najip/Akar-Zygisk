mod companion;
mod constants;
mod dl;
mod env_detect;
mod logfile;
mod root_impl;
mod settings;
mod utils;
mod zn;
mod zygiskd;

use crate::constants::ZKSU_VERSION;

fn start() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "companion" {
        let fd: i32 = args[2].parse().unwrap();
        companion::entry(fd);
        return;
    } else if args.len() == 2 && args[1] == "version" {
        println!("Akar Zygisk daemon {}", ZKSU_VERSION);
        return;
    } else if args.len() == 2 && args[1] == "root" {
        root_impl::setup();
        println!("root impl: {}", root_impl::describe());
        return;
    }

    utils::switch_mount_namespace(1).expect("switch mnt ns");
    root_impl::setup();
    log::info!("current root impl: {}", root_impl::describe());
    zygiskd::main().expect("zygiskd main");
}

fn main() {
    let process = std::env::args().next().unwrap();
    let nice_name = process.split('/').last().unwrap();
    logfile::init(nice_name);

    start();
}
