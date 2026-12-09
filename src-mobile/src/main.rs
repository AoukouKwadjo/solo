// Sur le bureau, pour essayer l'app sans téléphone. Sur Android, le point
// d'entrée est `run`, marqué `mobile_entry_point`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    solo_mobile_lib::run()
}
