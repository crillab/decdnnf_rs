use anyhow::{anyhow, Context, Result};
use clap::{Arg, ArgMatches};
use decdnnf_rs::{
    Assumptions, BinaryReader, BinaryWriter, C2dWriter, CNFFormula, D4Reader, D4Writer,
    DecisionDNNF, DecisionDNNFChecker, DecisionDNNFReader, DecisionDNNFWriter, DimacsCNFReader,
    Literal, SmartReader,
};
use log::{info, warn};
use std::{
    fs::{self, File},
    io::{BufReader, Write},
    path::PathBuf,
    time::SystemTime,
};

const ARG_INPUT: &str = "ARG_INPUT";
const ARG_INPUT_CNF: &str = "ARG_INPUT_CNF";
const ARG_INPUT_FORMAT: &str = "ARG_INPUT_FORMAT";
const ARG_N_VARS: &str = "ARG_N_VARS";
const ARG_DO_NOT_CHECK_DDNNF: &str = "ARG_DO_NOT_CHECK_DDNNF";

pub(crate) fn args_input<'a>() -> Vec<Arg<'a, 'a>> {
    vec![
        Arg::with_name(ARG_INPUT)
            .short("i")
            .long("input")
            .empty_values(false)
            .multiple(false)
            .help("the input file that contains the Decision-DNNF formula")
            .required(true),
        Arg::with_name(ARG_INPUT_FORMAT)
            .long("input-format")
            .empty_values(false)
            .multiple(false)
            .possible_values(&["bin", "d4", "smart"])
            .default_value("smart")
            .help("the format of the input file (default is smart)"),
        Arg::with_name(ARG_N_VARS)
            .long("n-vars")
            .empty_values(false)
            .multiple(false)
            .help(
                "sets the number of variables (must be higher are equal to the highest variable index)",
            ),
        Arg::with_name(ARG_DO_NOT_CHECK_DDNNF)
            .long("do-not-check")
            .takes_value(false)
            .help("do not check the correctness of the input Decision-DNNF"),
    ]
}

const ARG_ASSUMPTIONS: &str = "ARG_ASSUMPTIONS";

pub(crate) fn arg_assumptions<'a>() -> Arg<'a, 'a> {
    Arg::with_name(ARG_ASSUMPTIONS)
        .short("a")
        .long("assumptions")
        .empty_values(false)
        .multiple(false)
        .allow_hyphen_values(true)
        .help("sets some assumptions as a string of blank separated DIMACS literals")
}

pub(crate) fn read_assumptions(
    ddnnf: &DecisionDNNF,
    arg_matches: &ArgMatches<'_>,
) -> Result<Option<Assumptions>> {
    let ctx = "while parsing assumptions";
    let assumptions = if let Some(str_assumptions) = arg_matches.value_of(ARG_ASSUMPTIONS) {
        str_assumptions
            .split_whitespace()
            .map(|s| {
                str::parse::<isize>(s)
                    .map(Literal::from)
                    .map_err(|e| anyhow!(e))
            })
            .collect::<Result<Vec<_>, _>>()
            .context(ctx)
    } else {
        return Ok(None);
    };
    if let Ok(a) = &assumptions {
        if a.iter().any(|l| l.var_index() >= ddnnf.n_vars()) {
            return Err(
                anyhow!("an assumption refers to a variable that does not exist").context(ctx),
            );
        }
    }
    assumptions.map(|lits| Some(Assumptions::new(ddnnf.n_vars(), lits)))
}

pub(crate) fn arg_input_cnf<'a>() -> Arg<'a, 'a> {
    Arg::with_name(ARG_INPUT_CNF)
        .short("c")
        .long("cnf")
        .required(true)
        .empty_values(false)
        .multiple(false)
        .help("the equivalent CNF formula")
}

pub(crate) fn read_input_ddnnf(arg_matches: &ArgMatches<'_>) -> Result<DecisionDNNF> {
    log_time_for_step("Decision-DNNF reading", || {
        read_input_ddnnf_step(arg_matches)
    })
}

pub(crate) fn read_input_ddnnf_step(arg_matches: &ArgMatches<'_>) -> Result<DecisionDNNF> {
    let input_file_canonicalized = realpath_from_arg(arg_matches, ARG_INPUT)?;
    info!(
        "reading input file {:?}",
        input_file_canonicalized.display()
    );
    let file_reader = BufReader::new(File::open(input_file_canonicalized)?);
    let mut reader: Box<dyn DecisionDNNFReader<BufReader<File>>> =
        match arg_matches.value_of(ARG_INPUT_FORMAT).unwrap() {
            "bin" => Box::new(BinaryReader),
            "d4" => Box::new(D4Reader::default()),
            "smart" => Box::new(SmartReader::default()),
            _ => unreachable!(),
        };
    let do_not_check = arg_matches.is_present(ARG_DO_NOT_CHECK_DDNNF);
    if do_not_check {
        info!("skipping input formula correctness checks; an incorrect input formula may lead to an undefined behavior");
        DecisionDNNFReader::<BufReader<File>>::set_do_not_check(reader.as_mut(), true);
    }
    let mut ddnnf = reader
        .read(file_reader)
        .context("while parsing the input Decision-DNNF")?;
    if let Some(str_n) = arg_matches.value_of(ARG_N_VARS) {
        let n = str::parse::<usize>(str_n)
            .context("while parsing the number of variables provided on the command line")?;
        ddnnf.update_n_vars(n);
    }
    if !do_not_check {
        let checking_data = DecisionDNNFChecker::check(&ddnnf);
        for w in checking_data.warnings() {
            warn!("{w}");
        }
        if let Some(e) = checking_data.error() {
            return Err(anyhow!("{e}"));
        }
    }
    info!("number of variables: {}", ddnnf.n_vars());
    info!("number of nodes: {}", ddnnf.n_nodes());
    info!("number of edges: {}", ddnnf.n_edges());
    Ok(ddnnf)
}

pub(crate) fn read_input_cnf(arg_matches: &ArgMatches<'_>) -> Result<CNFFormula> {
    log_time_for_step("CNF reading", || read_input_cnf_step(arg_matches))
}

pub(crate) fn read_input_cnf_step(arg_matches: &ArgMatches<'_>) -> Result<CNFFormula> {
    let input_file_canonicalized = realpath_from_arg(arg_matches, ARG_INPUT_CNF)?;
    info!("reading input file {}", input_file_canonicalized.display());
    let file_reader = BufReader::new(File::open(input_file_canonicalized)?);
    let cnf = DimacsCNFReader::read(file_reader).context("while parsing the input CNF")?;
    info!("number of variables: {}", cnf.n_vars());
    info!("number of clauses: {}", cnf.n_clauses());
    Ok(cnf)
}

pub(crate) fn realpath_from_arg(arg_matches: &ArgMatches<'_>, arg: &str) -> Result<PathBuf> {
    let file_path = arg_matches.value_of(arg).unwrap();
    fs::canonicalize(PathBuf::from(file_path))
        .with_context(|| format!(r#"while opening file "{file_path}""#))
}

pub(crate) fn print_dimacs_model(model: &[Literal]) {
    print!("v");
    for l in model {
        print!(" {l}");
    }
    println!(" 0");
}

pub(crate) fn log_time_for_step<F, T>(step_name: &str, step: F) -> T
where
    F: FnOnce() -> T,
{
    let start_time = SystemTime::now();
    info!("starting {step_name}");
    let result = step();
    info!("{step_name} took {:?}", start_time.elapsed().unwrap());
    result
}

const ARG_OUTPUT: &str = "ARG_OUTPUT";
const ARG_OUTPUT_OVERWRITE: &str = "ARG_OUTPUT_OVERWRITE";
const ARG_OUTPUT_FORMAT: &str = "ARG_OUTPUT_FORMAT";

pub(crate) fn args_output<'a>() -> Vec<Arg<'a, 'a>> {
    vec![
        Arg::with_name(ARG_OUTPUT)
            .short("o")
            .long("output")
            .empty_values(false)
            .multiple(false)
            .help("the output file for the generated formula (default is stdout)"),
        Arg::with_name(ARG_OUTPUT_OVERWRITE)
            .long("overwrite-output")
            .takes_value(false)
            .help("overwrite the output file if it exists"),
        Arg::with_name(ARG_OUTPUT_FORMAT)
            .short("f")
            .long("output-format")
            .empty_values(false)
            .multiple(false)
            .possible_values(&["bin", "c2d", "d4"])
            .default_value("d4")
            .help("the output format for the generated formula (default is d4)"),
    ]
}

pub(crate) fn create_output_file_writer(arg_matches: &ArgMatches<'_>) -> Result<Box<dyn Write>> {
    if let Some(output) = arg_matches.value_of(ARG_OUTPUT) {
        let output_file = if arg_matches.is_present(ARG_OUTPUT_OVERWRITE) {
            File::create(output).context("while creating output file")?
        } else {
            File::create_new(output).context("while creating output file")?
        };
        info!(
            "using {} as output file",
            fs::canonicalize(PathBuf::from(output))
                .context("while canonicalizing output path")?
                .display()
        );
        Ok(Box::new(output_file))
    } else {
        info!("using standard output for the generated formula");
        Ok(Box::new(std::io::stdout()))
    }
}

pub(crate) fn create_output_formula_writer<W>(
    arg_matches: &ArgMatches<'_>,
) -> Box<dyn DecisionDNNFWriter<W>>
where
    W: Write,
{
    match arg_matches.value_of(ARG_OUTPUT_FORMAT).unwrap() {
        "bin" => Box::new(BinaryWriter),
        "c2d" => Box::new(C2dWriter),
        "d4" => Box::new(D4Writer),
        _ => unreachable!(),
    }
}
