use super::{cli_manager, common};
use anyhow::{anyhow, Context, Result};
use clap::{App, AppSettings, Arg, ArgMatches, SubCommand};
use decdnnf_rs::{
    semiring::{self, SemiringItemType},
    Literal, ModelCounter, Monoid, Semiring, SemiringInteger, SemiringJSON,
};
use log::info;
use rustc_hash::FxHashMap;
use std::{fs::File, io::BufReader, rc::Rc};

#[derive(Default)]
pub struct Command;

const CMD_NAME: &str = "model-counting";

const ARG_SEMIRING: &str = "ARG_SEMIRING";

impl<'a> super::command::Command<'a> for Command {
    fn name(&self) -> &str {
        CMD_NAME
    }

    fn clap_subcommand(&self) -> App<'a, 'a> {
        SubCommand::with_name(CMD_NAME)
            .about("counts the models of the formula")
            .setting(AppSettings::DisableVersion)
            .args(&common::args_input())
            .arg(common::arg_assumptions())
            .arg(
                Arg::with_name(ARG_SEMIRING)
                    .short("s")
                    .long("semiring")
                    .empty_values(false)
                    .multiple(false)
                    .help("the input file that contains the semiring used to count")
                    .required(false),
            )
            .arg(cli_manager::logging_level_cli_arg())
    }

    fn execute(&self, arg_matches: &ArgMatches<'_>) -> anyhow::Result<()> {
        if arg_matches.is_present(ARG_SEMIRING) {
            let semiring_json = read_semiring(arg_matches).context("while reading the semiring")?;
            if semiring_json.is_integer_number_type() {
                let semiring = semiring_json.semiring(&monoid_fn)?;
                let weights = semiring_json
                    .weights_integer()
                    .context("while reading the weights from the semiring file")?;
                execute_for_semiring(arg_matches, semiring, weights)
            } else if semiring_json.is_float_number_type() {
                let semiring = semiring_json.semiring(&monoid_fn)?;
                let weights = semiring_json
                    .weights_float()
                    .context("while reading the weights from the semiring file")?;
                execute_for_semiring(arg_matches, semiring, weights)
            } else {
                unreachable!()
            }
        } else {
            execute_for_semiring::<SemiringInteger>(
                arg_matches,
                semiring::counting_semiring(),
                None,
            )
        }
    }
}

fn monoid_fn<T>(s: &str) -> Result<Monoid<T>>
where
    T: SemiringItemType,
{
    Ok(match s {
        "+" | "sum" => semiring::sum_monoid(),
        "*" | "product" => semiring::product_monoid(),
        "min" => semiring::min_monoid(),
        "max" => semiring::max_monoid(),
        s => return Err(anyhow!(r#"no such semiring: "{s}""#)),
    })
}

fn read_semiring(arg_matches: &ArgMatches<'_>) -> Result<SemiringJSON> {
    let input_file_canonicalized = common::realpath_from_arg(arg_matches, ARG_SEMIRING)?;
    info!(
        "reading semiring file {}",
        input_file_canonicalized.display()
    );
    let file_reader = BufReader::new(File::open(input_file_canonicalized)?);
    serde_json::from_reader(file_reader).context("while reading the semiring JSON file")
}

fn execute_for_semiring<T>(
    arg_matches: &ArgMatches<'_>,
    semiring: Semiring<T>,
    weights: Option<FxHashMap<Literal, T>>,
) -> anyhow::Result<()>
where
    T: SemiringItemType,
{
    semiring.check_semiring()?;
    let ddnnf = common::read_input_ddnnf(arg_matches)?;
    let assumptions = common::read_assumptions(&ddnnf, arg_matches)?;
    let mut model_counter = ModelCounter::<T>::new(&ddnnf, false);
    info!("semiring is {semiring}");
    model_counter
        .set_semiring(semiring)
        .context("while setting the semiring")?;
    if let Some(weights_map) = weights {
        let mut weights_vec = vec![None; ddnnf.n_vars() << 1];
        for (k, v) in weights_map {
            if k.into_usize() >= weights_vec.len() {
                return Err(anyhow!("literal {k} in weights i out of bounds"));
            }
            weights_vec[k.into_usize()] = Some(v);
        }
        model_counter.set_weights(weights_vec).unwrap();
    }
    if let Some(a) = assumptions {
        model_counter.set_assumptions(Rc::new(a));
    }
    let global_count = common::log_time_for_step("model counting", || model_counter.global_count());
    println!("{global_count}");
    Ok(())
}
