//! SC-004: generated sequences of actions, compared after every action with
//! the separate model in `common/model.rs`.

mod common;

use kora_library::model::{FailureReason, FeedAddress};
use kora_library::refresh::{RefreshOutcome, RefreshRequest};
use kora_library::{Library, MemoryStore};

use common::Counter;
use common::model::{Action, Model, Retrieval, Rng, World, generate, observe};

const SEEDS: u64 = 10_000;
/// Every tenth seed runs up to 200 actions and the others up to 50, which
/// keeps the suite to seconds in a debug build.
const MOST_ACTIONS: usize = 200;
const MOST_ACTIONS_USUALLY: usize = 50;

/// What an action returned, compared between the library and the model.
#[derive(Debug, PartialEq, Eq)]
enum Reply {
    Nothing,
    Value(String),
    Refresh(Option<RefreshRequest>, RefreshOutcome),
}

fn settle(
    world: &World,
    request: &RefreshRequest,
    retrieval: Retrieval,
) -> Result<Vec<u8>, FailureReason> {
    match retrieval {
        Retrieval::Serve => world.serve(&request.url).ok_or(FailureReason::Unreachable),
        Retrieval::Garbage => Ok(b"<html>not a feed</html>".to_vec()),
        Retrieval::Fail(reason) => Err(reason),
    }
}

/// Complete `request` in both, keep any follow-up for later, and return what
/// each said.
fn complete(
    library: &Library<MemoryStore>,
    model: &mut Model,
    world: &mut World,
    request: RefreshRequest,
    retrieval: Retrieval,
    base: u128,
) -> (Reply, Reply) {
    let (got, want) = match settle(world, &request, retrieval) {
        Ok(bytes) => (
            library
                .complete_refresh(&request, &bytes, &mut Counter::new(base))
                .unwrap(),
            model.complete_refresh(&request, &bytes, &mut Counter::new(base)),
        ),
        Err(reason) => (
            library.fail_refresh(&request, reason).unwrap(),
            model.fail_refresh(&request, reason),
        ),
    };
    if let RefreshOutcome::Updated {
        follow_up: Some(follow_up),
        ..
    } = &got
    {
        world.pending.push(follow_up.clone());
    }
    (
        Reply::Refresh(Some(request.clone()), got),
        Reply::Refresh(Some(request), want),
    )
}

fn run(
    library: &Library<MemoryStore>,
    model: &mut Model,
    world: &mut World,
    rng: &mut Rng,
    action: &Action,
    base: u128,
) -> (Reply, Reply) {
    fn reply<T: std::fmt::Debug>(result: T) -> Reply {
        Reply::Value(format!("{result:?}"))
    }
    match action.clone() {
        Action::Mutate(k, mutation) => {
            world.mutate(rng, k, mutation);
            (Reply::Nothing, Reply::Nothing)
        }
        Action::Add { url, garbage } => {
            let address = FeedAddress::parse(&url).unwrap();
            let bytes = match garbage {
                true => b"garbage".to_vec(),
                false => world.serve(&address.secured()).unwrap(),
            };
            (
                reply(library.add_show(&address, &bytes, &mut Counter::new(base))),
                reply(model.add_show(&address, &bytes, &mut Counter::new(base))),
            )
        }
        Action::Remove(show) => (
            reply(library.remove_show(show)),
            reply(model.remove_show(show)),
        ),
        Action::Refresh(show, retrieval) => {
            let (got, want) = (library.begin_refresh(show), model.begin_refresh(show));
            match (got, want) {
                (Ok(got), Ok(want)) if got == want => {
                    complete(library, model, world, got, retrieval, base)
                }
                (got, want) => (reply(got), reply(want)),
            }
        }
        Action::Begin(show) => {
            let (got, want) = (library.begin_refresh(show), model.begin_refresh(show));
            if let (Ok(got), Ok(want)) = (&got, &want)
                && got == want
            {
                world.pending.push(got.clone());
            }
            (reply(got), reply(want))
        }
        Action::Complete(at, retrieval) => {
            let request = world.pending.remove(at);
            complete(library, model, world, request, retrieval, base)
        }
        Action::Import(opml) => (
            reply(library.import(&opml, &mut Counter::new(base))),
            reply(model.import(&opml, &mut Counter::new(base))),
        ),
        Action::PlayNext(e) => (reply(library.play_next(e)), reply(model.play_next(e))),
        Action::AddToEnd(e) => (reply(library.add_to_end(e)), reply(model.add_to_end(e))),
        Action::Move(e, before) => (
            reply(library.move_in_up_next(e, before)),
            reply(model.move_in_up_next(e, before)),
        ),
        Action::Dequeue(e) => (
            reply(library.remove_from_up_next(e)),
            reply(model.remove_from_up_next(e)),
        ),
        Action::MarkPlayed(e) => (reply(library.mark_played(e)), reply(model.mark_played(e))),
        Action::MarkUnplayed(e) => (
            reply(library.mark_unplayed(e)),
            reply(model.mark_unplayed(e)),
        ),
        Action::Progress(e, p) => (reply(library.progress(e, p)), reply(model.progress(e, p))),
        Action::Seek(e, p) => (reply(library.seek(e, p)), reply(model.seek(e, p))),
        Action::Stop(e, p, length) => (
            reply(library.stop(e, p, length)),
            reply(model.stop(e, p, length)),
        ),
        Action::Finish(e, p) => (reply(library.finish(e, p)), reply(model.finish(e, p))),
        Action::Start(e) => (reply(library.start(e)), reply(model.start(e))),
    }
}

fn run_seed(seed: u64) {
    let mut rng = Rng::new(seed);
    let mut world = World::new(&mut rng);
    let library = Library::new(MemoryStore::new());
    let mut model = Model::default();
    let most = match seed % 10 {
        0 => MOST_ACTIONS,
        _ => MOST_ACTIONS_USUALLY,
    };
    let actions = 1 + rng.below(most);
    let mut history = Vec::new();
    for step in 0..actions {
        let action = generate(&mut rng, &model, &world);
        history.push(action.clone());
        let base = (step as u128 + 1) << 64;
        let (got, want) = run(&library, &mut model, &mut world, &mut rng, &action, base);
        assert_eq!(
            got, want,
            "failing seed {seed}, step {step}: replies differ after {history:#?}"
        );
        assert_eq!(
            observe(&library),
            model.snapshot(),
            "failing seed {seed}, step {step}: state differs after {history:#?}"
        );
    }
}

#[test]
fn generated_sequences_match_the_model() {
    let threads = std::thread::available_parallelism().map_or(4, usize::from) as u64;
    std::thread::scope(|scope| {
        for first in 0..threads {
            scope.spawn(move || {
                for seed in (first..SEEDS).step_by(threads as usize) {
                    if let Err(panic) = std::panic::catch_unwind(|| run_seed(seed)) {
                        eprintln!("generated_sequences_match_the_model: failing seed {seed}");
                        std::panic::resume_unwind(panic);
                    }
                }
            });
        }
    });
}
