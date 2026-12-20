#![cfg_attr(all(feature="desktop",not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(feature="desktop"),allow(dead_code,unused_imports))]

#[cfg(feature="desktop")]
mod geometry;
mod inverse_opt;
mod linear;
mod material;
mod project;
mod rpm;
mod solver;
mod tree;
#[cfg(feature="desktop")]
mod ui;
mod validation;
mod sorption_cycle;
#[cfg(feature="desktop")]
mod view;
mod weather;
mod time_window;
mod collection;
mod probe_geometry;

use anyhow::{Result, bail};
use std::path::Path;

fn start() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--check-result") if args.len()==3=>{
            let out=solver::Outcome::saved_report(Path::new(&args[1]))?;
            let f=std::fs::OpenOptions::new().create_new(true).write(true).open(Path::new(&args[2]))?;
            serde_json::to_writer_pretty(f,&out)?;
        }
        Some("--check-result")=>bail!("--check-result ERGEBNIS.json NEUER_BERICHT.json"),
        Some("--check-collection") if args.len()==3=>{
            let report=collection::check(Path::new(&args[1]))?;
            validation::write(Path::new(&args[2]),&report)?;
            if report["passed"]!=true{bail!("Beispiele unvollständig. Siehe Prüfbericht.");}
        }
        Some("--check-collection")=>bail!("--check-collection BALKENKOPF_VERZEICHNIS PRÜFUNG.json"),
        Some("--convergence"|"--convergence-series"|"--convergence-plan"|"--convergence-sync"|"--convergence-sync-series") if args.len()==5=>{
            use solver::convergence;
            let file=Path::new(&args[4]);
            anyhow::ensure!(!file.exists(),"Für die Netzprüfung eine neue Ausgabedatei angeben.");
            let model=project::Project::read(Path::new(&args[1]))?;
            let req=convergence::Request{hours:args[2].parse()?,scope:convergence::Scope::parse(&args[3])?};
            if args[0]=="--convergence-plan"{
                let plan=convergence::preview(&model,req)?;
                let stream=std::fs::OpenOptions::new().create_new(true).write(true).open(file)?;
                serde_json::to_writer_pretty(stream,&plan)?;
            }else{
                let run=if args[0].starts_with("--convergence-sync"){convergence::aligned}else{convergence::analyze};
                let study=run(model,req,&|msg,_|{
                    if std::env::var_os("HYGRO3D_PROGRESS").is_some(){eprintln!("{msg}");} Ok(())
                })?;
                if args[0].ends_with("-series"){study.series_csv(file)?;}else{study.save(file)?;}
            }
        },
        Some("--convergence"|"--convergence-series"|"--convergence-plan"|"--convergence-sync"|"--convergence-sync-series")=>bail!("Aufruf: --convergence oder --convergence-sync PROJEKT.json STUNDEN whole|zones|front|strip:INDEX:RAND_MM AUSGABE.json"),
        Some("--window") if matches!(args.len(),5|6)=>time_window::save_new(
            Path::new(&args[1]),&args[2],&args[3],Path::new(&args[4]),
            if args.len()==6{args[5].parse()?}else{0})?,
        Some("--window")=>bail!("--window PROJEKT.json VON_UTC BIS_UTC NEU.json [VORLAUF_STUNDEN]"),
        Some("--weather-summary") if args.len()==3=>{
            let p=project::Project::read(Path::new(&args[1]))?;
            validation::write(Path::new(&args[2]),&serde_json::to_value(time_window::overview(&p)?)?)?;
        }
        Some("--weather-summary")=>bail!("--weather-summary PROJEKT.json ÜBERBLICK.json"),
        Some("--check-project") if args.len()==3=>{
            let p=project::Project::read(Path::new(&args[1]))?;
            let w=weather::Weather::load(&p.climate,&|_,_|Ok(()))?;
            validation::write(Path::new(&args[2]),&solver::input_audit(&p,&w)?)?;
        }
        Some("--check-project")=>bail!("--check-project PROJEKT.json PRÜFUNG.json"),
        Some("--gardner") if args.len()==8=>validation::write(
            Path::new(&args[7]),&solver::gardner_audit(args[1].parse()?,args[2].parse()?,
                args[3].parse()?,args[4].parse()?,args[5].parse()?,args[6].parse()?)?)?,
        Some("--gardner")=>bail!("Aufruf: --gardner DIMENSION N LOKAL STEPS KNOTEN DARCY AUSGABE.json"),
        Some("--air-clock") if args.len()==4=>solver::air_clock_check(Path::new(&args[1]),args[2].parse()?,Path::new(&args[3]))?,
        Some("--air-clock")=>bail!("Aufruf: --air-clock KLIMA.csv ABLESUNGEN AUSGABE.csv"),
        Some("--verify-trace-space") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::trace_space()?)?,
        Some("--verify-trace-space")=>bail!("Aufruf: --verify-trace-space AUSGABE.json"),
        Some("--verify-trace") if args.len()==4=>validation::write(
            Path::new(&args[3]),&solver::verify_trace(&project::Project::read(Path::new(&args[1]))?,args[2].parse()?)?)?,
        Some("--verify-trace")=>bail!("Aufruf: --verify-trace PROJEKT.json MATERIALINDEX AUSGABE.json"),
        Some("--verify-multiaxial") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::multi_time()?)?,
        Some("--verify-multiaxial")=>bail!("Aufruf: --verify-multiaxial AUSGABE.json"),
        Some("--verify-time") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::verify_time()?)?,
        Some("--verify-time")=>bail!("Aufruf: --verify-time AUSGABE.json"),
        Some("--verify-pressure") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::verify_pressure()?)?,
        Some("--darcy-check") if args.len()==4=>validation::write(
            Path::new(&args[3]),&material::darcy_audit(Path::new(&args[1]),Path::new(&args[2]))?)?,
        Some("--darcy-check")=>bail!("Aufruf: --darcy-check PROJEKT.json DRUCKPAARE.json AUSGABE.json"),
        Some("--m6-check") if args.len()==4=>validation::write(
            Path::new(&args[3]),&material::m6_audit(Path::new(&args[1]),&args[2])?)?,
        Some("--m6-check")=>bail!("Aufruf: --m6-check MATERIAL.m6 QUELLE AUSGABE.json"),
        Some("--align-probes") if args.len()==3=>{
            let p=project::Project::read(Path::new(&args[1]))?.align_gauges()?;
            solver::mesh_audit(&p)?;
            p.save(Path::new(&args[2]))?;
        }
        Some("--laboratory") if args.len()==4=>validation::write(Path::new(&args[3]),
            &solver::time_series_lab(Path::new(&args[1]),Path::new(&args[2]))?)?,
        Some("--laboratory")=>bail!("Aufruf: --laboratory PROJEKT.json SEKUNDEN.json AUSGABE.json"),
        Some("--front-check") if args.len()==8 && matches!(args[6].as_str(),"eu"|"sd")=>{
            let value=solver::front_check(Path::new(&args[1]),args[2].parse()?,args[3].parse()?,
                 args[4].parse()?,args[5].parse()?,args[6]=="sd")?;
            validation::write(Path::new(&args[7]),&value)?;
        }
        Some("--front-check")=>bail!("Aufruf: --front-check PROJEKT.json MATERIAL NX NT BEZUG_S eu|sd AUSGABE.json"),
        Some("--mesh-cells") if args.len()==3=>{
            let p=project::Project::read(Path::new(&args[1]))?;
            solver::mesh_cells_csv(&p,Path::new(&args[2]))?;
        }
        Some("--mesh-cells")=>bail!("Aufruf: --mesh-cells PROJEKT.json NEUE-ZELLEN.csv"),
        Some("--mesh-audit") if args.len()==3=>{
            let p=project::Project::read(Path::new(&args[1]))?;
            validation::write(Path::new(&args[2]),&solver::mesh_audit(&p)?)?;
        }
        Some("--align-probes"|"--mesh-audit")=>bail!("Aufruf: --align-probes oder --mesh-audit EINGABE.json AUSGABE.json"),
        Some("--sorption-cycle") if args.len()==5 => {
            let report=sorption_cycle::audit(Path::new(&args[1]),args[2].parse()?,Path::new(&args[3]))?;
            validation::write(Path::new(&args[4]), &report)?;
        }
        Some("--uptake") if args.len()==6 => {
            let vapor=match args[4].as_str(){
                "liquid"=>false,"coupled"=>true,_=>bail!("Transportart liquid oder coupled")};
            validation::write(Path::new(&args[5]),&solver::uptake_audit(Path::new(&args[1]),
                     args[2].parse()?,args[3].parse()?,vapor)?)?
        }
        Some("--uptake") => bail!("--uptake PROJEKT.json MATERIAL_INDEX ZELLEN liquid|coupled ERGEBNIS.json"),
        Some("--cavity-case") if args.len()==5=>validation::write(
            Path::new(&args[4]),&solver::cavity_reference(args[1].parse()?,args[2].parse()?,args[3].parse()?)?)?,
        Some("--cavity-case")=>bail!("--cavity-case N RAYLEIGH DIMENSION ERGEBNIS.json"),
        Some("--verify-circulation"|"--verify-circulation-full") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::circulation_audit(args[0]=="--verify-circulation-full")?)?,
        Some("--verify-coupling") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::coupling_audit()?)?,
        Some("--manufactured") if args.len()==2=>validation::write(
            Path::new(&args[1]),&solver::manufactured_audit()?)?,
        Some("--inverse-solve") if args.len() == 3 => validation::write(
            Path::new(&args[2]),
            &inverse_opt::solve(Path::new(&args[1]))?,
        )?,
        Some("--inverse-solve") => bail!("--inverse-solve MESSBLÖCKE.json ERGEBNIS.json"),
        Some("--chamber-case") if args.len() == 3 => std::fs::write(
            &args[2],
            serde_json::to_vec(&validation::chamber_case(Path::new(&args[1]))?)?,
        )?,
        Some("--chamber-case") => bail!("--chamber-case AUFTRAG.json ERGEBNIS.json"),
        Some("--structure-case") if args.len() == 3 => std::fs::write(
            &args[2],
            serde_json::to_vec(&validation::inverse_case(Path::new(&args[1]))?)?,
        )?,
        Some("--structure-case") => bail!("--structure-case AUFTRAG.json ERGEBNIS.json"),
        Some("--inverse-case") if args.len() == 3 => validation::write(
            Path::new(&args[2]),
            &validation::inverse_case(Path::new(&args[1]))?,
        )?,
        Some("--inverse-case") => bail!("--inverse-case AUFTRAG.json ERGEBNIS.json"),
        Some("--hb-adapt") if args.len() == 3 => validation::write(
            Path::new(&args[2]),
            &validation::hamstad_adaptive(args[1].parse()?)?,
        )?,
        Some("--hb-adapt") => bail!("--hb-adapt STUFE AUSGABE.json"),
        Some("--run-adaptive") if args.len() == 5 => {
            let p = project::Project::read(Path::new(&args[1]))?;
            let weather = weather::Weather::load(&p.climate, &|_, _| Ok(()))?;
            let out =
                solver::run_adaptive(p, weather, args[2].parse()?, args[3].parse()?, &|_, _| {
                    Ok(())
                })?;
            serde_json::to_writer(std::fs::File::create(&args[4])?, &out)?;
        }
        Some("--run-adaptive") => bail!("--run-adaptive PROJEKT RUNDEN MAX_ZELLEN ERGEBNIS"),
        Some("--transport-test") if (2..=3).contains(&args.len()) => {
            let v = solver::transport_audit(args.get(2).map(Path::new))?;
            validation::write(Path::new(&args[1]), &v)?;
            if v["passed"] != true {
                bail!("Prüfung der lokalen Verfeinerung fehlgeschlagen")
            }
        }
        Some("--transport-test") => bail!("--transport-test AUSGABE.json [BEISPIELORDNER]"),
        Some("--wall-ledger") if args.len() == 5 => validation::write(
            Path::new(&args[4]),
            &validation::wall_ledger(args[1].parse()?, args[2].parse()?, args[3].parse()?)?,
        )?,
        Some("--wall-ledger") => bail!("--wall-ledger WAND ZELLEN TEILSCHRITTE AUSGABE"),
        Some("--en-compare") if args.len() == 2 => {
            validation::write(Path::new(&args[1]), &validation::en_compare()?)?
        }
        Some("--hamstad-study") if args.len()==6 => validation::write(Path::new(&args[5]),
            &validation::hamstad_study(args[1].parse()?,args[2].parse()?,args[3].parse()?,&args[4])?)?,
        Some("--hamstad-study") => bail!("--hamstad-study FALL NETZFAKTOR ZEITFAKTOR base|formula|robin|kg|volume|hydraulic AUSGABE.json"),
        Some("--hamstad") if args.len() == 4 => validation::write(
            Path::new(&args[3]),
            &validation::hamstad(args[1].parse()?, args[2].parse()?)?,
        )?,
        Some("--hamstad") => bail!("--hamstad FALL STUFE AUSGABE.json"),
        Some("--phase-lab") if args.len() == 3 => {
            let v = solver::climate_run(Path::new(&args[1]))?;
            validation::write(Path::new(&args[2]), &v)?;
            if v["balance_ok"] != true {
                bail!("Laborbilanz außerhalb der Toleranz")
            }
        }
        Some("--phase-test") if args.len() != 2 => bail!("--phase-test AUSGABE.json"),
        Some("--en-compare") => bail!("--en-compare AUSGABE.json"),
        Some("--phase-lab") => bail!("--phase-lab VERSUCH.json AUSGABE.json"),
        Some("--phase-test") if args.len() == 2 => {
            let v = solver::climate_audit()?;
            validation::write(Path::new(&args[1]), &v)?;
            if v["passed"] != true {
                bail!("Fehler in der Luft- oder Eisbilanz")
            }
        }
        Some("--sorption-path") if args.len() == 3 => {
            validation::write(Path::new(&args[2]), &rpm::experiment(Path::new(&args[1]))?)?
        }
        Some("--chamber") if args.len() == 5 => std::fs::write(
            &args[4],
            serde_json::to_vec(&validation::chamber_run(
                Path::new(&args[1]),
                &args[2],
                args[3].parse()?,
            )?)?,
        )?,
        Some("--chamber") => bail!("--chamber EINGABE VARIANTE STUNDEN AUSGABE"),
        Some("--frame-case") if args.len() == 7 => std::fs::write(
            &args[6],
            serde_json::to_vec(&validation::frame_case(
                args[1].parse()?,
                args[2].parse()?,
                args[3].parse()?,
                &args[4],
                args[5].parse()?,
            )?)?,
        )?,
        Some("--frame-case") => {
            bail!("--frame-case FALL ZELLEN TEILSCHRITTE VARIANTE QUERNETZ AUSGABE")
        }
        Some("--start-case") if args.len() == 6 => validation::write(
            Path::new(&args[5]),
            &validation::conditioning(
                args[1].parse()?,
                args[2].parse()?,
                args[3].parse()?,
                Path::new(&args[4]),
            )?,
        )?,
        Some("--start-case") => bail!("--start-case FALL ZELLEN TEILSCHRITTE MATERIALIEN AUSGABE"),
        Some("--scale-case") if args.len() == 6 => validation::write(
            Path::new(&args[5]),
            &validation::scale_case(
                args[1].parse()?,
                args[2].parse()?,
                args[3].parse()?,
                &args[4],
            )?,
        )?,
        Some("--cup-grid") if args.len() == 6 => validation::write(
            Path::new(&args[5]),
            &validation::cup_grid(
                args[1].parse()?,
                args[2].parse()?,
                args[3].parse()?,
                &args[4],
            )?,
        )?,
        Some("--cup-case") if args.len() == 3 => validation::write(
            Path::new(&args[2]),
            &validation::cup_chamber(args[1].parse()?)?,
        )?,
        Some("--cup-test") if args.len() == 2 => {
            validation::write(Path::new(&args[1]), &validation::cup_audit()?)?
        }
        Some("--cycle-test") if args.len() == 2 => {
            validation::write(Path::new(&args[1]), &validation::cycle_test()?)?
        }
        Some("--memory-case") if args.len() == 3 => validation::write(
            Path::new(&args[2]),
            &validation::memory_chamber(args[1].parse()?)?,
        )?,
        Some("--memory-drying") if args.len() == 2 => {
            validation::write(Path::new(&args[1]), &validation::drying_memory()?)?
        }
        Some("--drying") if args.len() == 2 => {
            validation::write(Path::new(&args[1]), &validation::drying()?)?
        }
        Some(
            "--export-scale" | "--export-cup" | "--export-film" | "--export-lab" | "--export-pores"
            | "--export-memory",
        ) if args.len() == 2 => {
            let dir = Path::new(&args[1]);
            std::fs::create_dir_all(dir)?;
            for m in if args[0] == "--export-scale" {
                validation::scale_materials()?
            } else if args[0] == "--export-cup" {
                validation::cup_materials(75)?
            } else if args[0] == "--export-film" {
                validation::cup_materials(71)?
            } else if args[0] == "--export-memory" {
                validation::lock_materials()?
            } else if args[0] == "--export-pores" {
                validation::pore_materials()?
            } else {
                validation::dynamic_materials()?
            } {
                std::fs::write(
                    dir.join(format!("{}.json", m.name)),
                    serde_json::to_string_pretty(&m)?,
                )?;
            }
        }
        Some("--physics-case") if args.len() == 4 => {
            let report = validation::trial(20, 2, args[1].parse()?, false, args[2].parse()?)?;
            validation::write(Path::new(&args[3]), &report)?;
        }
        Some("--transport") if args.len() == 3 => validation::write(
            Path::new(&args[2]),
            &validation::compare_models(args[1] == "WA2")?,
        )?,
        Some("--validate") => {
            let report = validation::suite()?;
            validation::write(
                Path::new(args.get(1).map_or("validation.json", String::as_str)),
                &report,
            )?;
            validation::check(&report)?;
        }
        Some("--iso10211-all") => {
            let report=validation::bridges::all()?;
            validation::write(Path::new(args.get(1).map_or("iso10211.json",String::as_str)), &report)?;
        }
        Some("--iso10211") => {
            let report = validation::bridge()?;
            validation::write(
                Path::new(args.get(1).map_or("iso10211-4.json", String::as_str)),
                &report,
            )?;
        }
        Some("--compare-lab" | "--compare-wa2" | "--compare-wa3" | "--compare-wa4") => {
            let case = args[0]
                .strip_prefix("--compare-wa")
                .unwrap_or("1")
                .parse()?;
            let report = validation::chamber(case)?;
            validation::write(
                Path::new(
                    args.get(1)
                        .unwrap_or(&format!("wa{case}-laborvergleich.json")),
                ),
                &report,
            )?;
        }
        #[cfg(feature="desktop")]
        Some("--verify-cad") => {
            if args.len() != 4 {
                bail!("Aufruf: --verify-cad fixture_dir model.ifc output.json");
            }
            let report = validation::cad_roundtrip(Path::new(&args[1]), Path::new(&args[2]))?;
            validation::write(Path::new(&args[3]), &report)?;
        }
        Some("--upgrade-project") => {
            if args.len() != 3 {
                bail!("Aufruf: --upgrade-project alt.json neu.json");
            }
            project::Project::read(Path::new(&args[1]))?.save(Path::new(&args[2]))?;
        }
        Some("--make-demo") => {
            let mut p = project::Project::demo()?;
            if args.len() > 2 {
                p.climate.mode = project::WeatherMode::Csv;
                p.climate.csv = args[2].clone();
                p.output_hours = 72;
            }
            p.save(Path::new(
                args.get(1).map_or("Beispiel.hygro.json", String::as_str),
            ))?;
        }
        Some("--adapt") if args.len() == 3 => {
            let o=solver::Outcome::open_file(Path::new(&args[1]))?;
            let mut p = o.project.clone();
            p.zones.extend(tree::mark(&o)?);
            tree::Mesh::build(&p)?;
            p.save(Path::new(&args[2]))?;
        }
        Some("--solar-check") if args.len()==3=>weather::solar::check(Path::new(&args[1]),Path::new(&args[2]))?,
        Some("--solar-check")=>bail!("--solar-check STUNDEN.csv ERGEBNIS.csv"),
        Some("--rain-panel") if args.len()==3=>weather::panel::check(Path::new(&args[1]),Path::new(&args[2]))?,
        Some("--rain-panel")=>bail!("--rain-panel INTERVALLE.csv ERGEBNIS.csv"),
        Some("--wdr-check") if args.len()==3=>validation::write(
            Path::new(&args[2]),&weather::rain_check(Path::new(&args[1]))?.into())?,
        Some("--wdr-check")=>bail!("--wdr-check INTERVALLE.csv ERGEBNIS.json"),
        Some("--detail-run"|"--energy-run"|"--air-run"|"--pressure-run") if (args[0]=="--detail-run" && args.len()==4) ||
            (matches!(args[0].as_str(),"--energy-run"|"--air-run"|"--pressure-run") && args.len()==5) => {
            let mut p=project::Project::read(Path::new(&args[1]))?;
            if matches!(args[0].as_str(),"--energy-run"|"--air-run"|"--pressure-run") {
                if args[0]=="--pressure-run" && !p.mixed_pressure {bail!("Flüssigwasserdruck im Projekt nicht aktiviert");}
                if args[0]=="--air-run" && p.air_ports.is_empty(){bail!("Keine Luftanschlüsse");}
                if args[3]==args[4] {bail!("Ergebnisdatei und CSV-Ausgabe müssen verschieden sein");}
                p.component_balance=true;
            }
            let mut weather=weather::Weather::load(&p.climate,&|_,_|Ok(()))?;
            let n=args[2].parse::<usize>()?;
            p.climate.limit_hours(&mut weather,n)?;
            let start=std::time::Instant::now();
            let progress=std::env::var_os("HYGRO3D_PROGRESS").is_some();
            let out=solver::run(p,weather,&|msg,_|{
                if progress{eprintln!("{:.3}s {msg}",start.elapsed().as_secs_f64());} Ok(())
            })?;
            let elapsed=start.elapsed().as_secs_f64();
            if args[0]=="--pressure-run"{out.pressure_csv(Path::new(&args[4]))?;}
            if args[0]=="--air-run"{out.air_csv(Path::new(&args[4]))?;}
            if args[0]=="--energy-run"{out.energy_csv(Path::new(&args[4]))?;}
            let cells=if out.leaves.is_empty(){out.project.cells.iter().flatten().count()}else{out.leaves.len()};
            let file=std::fs::File::create(&args[3])?;
            let mut summary=serde_json::json!({"project":out.project.name,"air_ports":out.project.air_ports,"hours":out.weather_hours,"probes":out.project.probes,"flux_probes":out.project.flux_probes,
                "cells":cells,"time_s":elapsed,"iterations":out.iterations,"steps":out.accepted_steps,"area_m2":out.outdoor_area_m2,
                "balance":out.boundary_totals,"mass_error_kg":out.water_balance_kg,
                "heat_error_j":out.heat_balance_j,"readings":out.readings});
            if let Some(item)=&out.warmup {summary["warmup"]=serde_json::to_value(item)?;}
            if let Some(item)=&out.movement {summary["movement"]=serde_json::to_value(item)?;}
            if let Some(item)=&out.radiation_coverage {summary["radiation_coverage"]=serde_json::to_value(item)?;}
            serde_json::to_writer(std::io::BufWriter::new(file),&summary)?;
        }
        Some("--detail-run") => bail!("--detail-run PROJEKT.json STUNDEN ERGEBNIS.json"),
        Some("--pressure-run") => bail!("--pressure-run PROJEKT.json STUNDEN ERGEBNIS.json DRUCK.csv"),
        Some("--air-run") => bail!("--air-run PROJEKT.json STUNDEN ERGEBNIS.json LUFT.csv"),
        Some("--energy-run") => bail!("--energy-run PROJEKT.json STUNDEN ERGEBNIS.json BILANZ.csv"),
        Some("--run") => {
            if args.len() != 3 {
                bail!("Aufruf: --run projekt.json ergebnis.json");
            }
            let p = project::Project::read(Path::new(&args[1]))?;
            let weather = weather::Weather::load(&p.climate, &|_, _| Ok(()))?;
            let out = solver::run(p, weather, &|_, _| Ok(()))?;
            serde_json::to_writer(std::fs::File::create(&args[2])?, &out)?;
        }
        #[cfg(feature="desktop")]
        Some("--inspect-cad") => {
            if args.len() < 3 {
                bail!("Aufruf: --inspect-cad model.ifc output.json [m/ZE]");
            }
            let units = args.get(3).map_or(Ok(0.), |value| value.parse::<f64>())?;
            let imp = geometry::read(Path::new(&args[1]), units, true)?;
            let parts=imp.parts.iter().map(|p|serde_json::json!({"name":p.name,"triangles":p.triangles.len(),
                "outline":p.outline.len(),"lines":p.lines.len(),"layers":p.layers,"bounds_m":geometry::bounds(p.points())})).collect::<Vec<_>>();
            validation::write(
                Path::new(&args[2]),
                &serde_json::json!({"source":imp.source,"parts":parts,"messages":imp.messages}),
            )?;
        }
        #[cfg(not(feature="desktop"))]
        _ => bail!("Konsolenmodus erwartet einen Rechenauftrag, z. B. --run PROJEKT.json ERGEBNIS.json"),
        #[cfg(feature="desktop")]
        arg => {
            let outcome = if arg == Some("--open-result") {
                let path = args
                    .get(1)
                    .ok_or_else(|| anyhow::anyhow!("Ergebnisdatei fehlt"))?;
                Some(solver::Outcome::open_file(Path::new(path))?)
            } else {
                None
            };
            let example = if arg == Some("--example-cut") {
                Some(geometry::read(
                    Path::new(args.get(1).ok_or_else(|| anyhow::anyhow!("IFC fehlt"))?),
                    0.,
                    true,
                )?)
            } else {
                None
            };
            let p = match (arg, &outcome) {
                (Some("--example-cut"), _) => project::Project::demo()?,
                (_, Some(out)) => out.project.clone(),
                (Some(path), None) => project::Project::read(Path::new(path))?,
                (None, None) => project::Project::demo()?
                    .adapt(0, 0.5, 12., true, None, 5., 2.)?
                    .adapt(1, 5., 40., true, None, 5., 2.)?
                    .adapt(2, 5., 40., true, None, 5., 2.)?,
            };
            let options = eframe::NativeOptions {
                viewport: eframe::egui::ViewportBuilder::default()
                    .with_inner_size([1390., 900.])
                    .with_min_inner_size([980., 690.]),
                ..Default::default()
            };
            eframe::run_native(
                "Hygro3D",
                options,
                Box::new(move |cc| {
                    let mut studio = ui::Studio::new(&cc.egui_ctx, p);
                    if let Some(import) = example {
                        studio.example_cut(import);
                    }
                    if let Some(out) = outcome {
                        studio.load_outcome(out)?;
                    }
                    Ok(Box::new(studio))
                }),
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = start() {
        eprintln!("{e:#}");
        let _ = std::fs::write("Hygro3D-Fehler.txt", format!("{e:#}\n"));
        #[cfg(feature="desktop")]
        if std::env::args().len() <= 1 {
            rfd::MessageDialog::new()
                .set_title("Hygro3D")
                .set_description(format!("{e:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1);
    }
}
