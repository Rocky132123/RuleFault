use rulefault::{Case, Job, Role, State};
use std::num::NonZeroU32;
fn main() {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        args = ["100", "20", "3", "5"].map(String::from).to_vec();
    }
    let values: Result<Vec<NonZeroU32>, _> = args.iter().map(|s| s.parse()).collect();
    let Ok([units, rate, original, revised]) = values.as_deref() else {
        eprintln!("Expected four positive integers: units rate original_hours revised_hours");
        std::process::exit(2);
    };
    let job = Job {
        units: *units,
        rate: *rate,
    };
    let mut case = Case::open(job, *original);
    println!(
        "Local simulation | {:?} | {:?}",
        case.state(),
        job.check(*original)
    );
    if case.state() == State::Feasible {
        return;
    }
    match case.propose(*revised) {
        Err(reason) => println!("Revision rejected: {reason:?}"),
        Ok(owner) => {
            println!("Route {:?} to {owner:?}", case.state());
            println!("Worker approval: {:?}", case.decide(Role::Worker, true));
            case.decide(Role::Supervisor, true)
                .expect("valid simulated decision");
            println!("Simulated supervisor decision: {:?}", case.state());
        }
    }
}
