use anda::Node;

use super::fail;
use crate::ports::{Console, Prompt};
use crate::state::State;

/// Where [`SelectModelsNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum SelectModelsOutcome {
    /// One or more models and the default model were picked and recorded.
    Selected,
    /// The input was not a valid selection.
    Invalid,
    /// Input ended without a choice, or could not be read; the error is recorded.
    Cancelled,
}

/// Lists the available models, marking last run's choices, and asks the user to pick one or
/// more: numbers separated by commas or spaces, ranges such as `1-3`, or `all`. Empty input
/// keeps last run's choices that are still available.
pub struct SelectModelsNode;

impl<E: Console + Prompt> Node<State, E> for SelectModelsNode {
    type Outcome = SelectModelsOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, SelectModelsOutcome) {
        let count = state.models.len();
        let kept: Vec<usize> = (0..count)
            .filter(|&i| state.previous.models.contains(&state.models[i]))
            .collect();
        env.write_line("Available models:");
        for (i, model) in state.models.iter().enumerate() {
            let mark = if kept.contains(&i) { " *" } else { "" };
            env.write_line(&format!("  {}. {model}{mark}", i + 1));
        }
        let prompt = if kept.is_empty() {
            format!("Select models (e.g. 1,3 or 1-{count} or all): ")
        } else {
            env.write_line("  * selected last time");
            format!("Select models (e.g. 1,3 or 1-{count} or all; Enter keeps *): ")
        };
        let input = match env.read_line(&prompt) {
            Ok(Some(input)) => input,
            Ok(None) => {
                fail(&mut state, "No model was selected.");
                return (state, SelectModelsOutcome::Cancelled);
            }
            Err(e) => {
                fail(&mut state, format!("Could not read the model choice: {e}"));
                return (state, SelectModelsOutcome::Cancelled);
            }
        };
        let chosen = if input.trim().is_empty() {
            if kept.is_empty() {
                env.write_line("Error: pick at least one model.");
                return (state, SelectModelsOutcome::Invalid);
            }
            kept
        } else {
            match parse_selection(&input, count) {
                Ok(chosen) => chosen,
                Err(message) => {
                    env.write_line(&format!("Error: {message}"));
                    return (state, SelectModelsOutcome::Invalid);
                }
            }
        };
        state.selected = chosen
            .into_iter()
            .map(|i| state.models[i].clone())
            .collect();
        state.model = state
            .previous
            .model
            .clone()
            .filter(|model| state.selected.contains(model))
            .unwrap_or_else(|| state.selected[0].clone());
        (state, SelectModelsOutcome::Selected)
    }
}

/// Turns a selection such as `1, 3-4` or `all` into zero-based indices below `count`, in list
/// order and without repeats.
fn parse_selection(input: &str, count: usize) -> Result<Vec<usize>, String> {
    let mut chosen = vec![false; count];
    for token in input
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
    {
        if token.eq_ignore_ascii_case("all") {
            chosen.fill(true);
            continue;
        }
        let number = |text: &str| {
            text.parse::<usize>()
                .ok()
                .filter(|n| (1..=count).contains(n))
                .ok_or_else(|| format!("\"{token}\" is not a model number from 1 to {count}."))
        };
        let (first, last) = match token.split_once('-') {
            Some((first, last)) => (number(first)?, number(last)?),
            None => {
                let n = number(token)?;
                (n, n)
            }
        };
        if first > last {
            return Err(format!("\"{token}\" is not a range from low to high."));
        }
        chosen[first - 1..last].fill(true);
    }
    let chosen: Vec<usize> = (0..count).filter(|&i| chosen[i]).collect();
    if chosen.is_empty() {
        return Err("pick at least one model.".into());
    }
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use crate::state::Previous;

    fn models() -> Vec<String> {
        ["a", "b", "c", "d"].map(String::from).to_vec()
    }

    fn select(input: &[&str], previous: Previous) -> (State, SelectModelsOutcome, ScriptedEnv) {
        let mut env = ScriptedEnv::default().with_lines(input);
        let state = State {
            models: models(),
            previous,
            ..State::default()
        };
        let (state, outcome) = SelectModelsNode.run(state, &mut env);
        (state, outcome, env)
    }

    fn previous(models: &[&str], model: Option<&str>) -> Previous {
        Previous {
            models: models.iter().map(ToString::to_string).collect(),
            model: model.map(str::to_string),
        }
    }

    #[test]
    fn parses_numbers_ranges_and_all() {
        assert_eq!(parse_selection("2", 4), Ok(vec![1]));
        assert_eq!(parse_selection("3, 1", 4), Ok(vec![0, 2]));
        assert_eq!(parse_selection("1-2 4", 4), Ok(vec![0, 1, 3]));
        assert_eq!(parse_selection("2,2,1-2", 4), Ok(vec![0, 1]));
        assert_eq!(parse_selection("ALL", 4), Ok(vec![0, 1, 2, 3]));
    }

    #[test]
    fn rejects_bad_numbers_and_ranges() {
        for bad in ["0", "5", "x", "1-5", "3-1", "1-", "-2", ",,"] {
            assert!(parse_selection(bad, 4).is_err(), "{bad}");
        }
    }

    #[test]
    fn records_the_selection_and_the_first_as_default() {
        let (state, outcome, _) = select(&["3,2"], Previous::default());

        assert_eq!(outcome, SelectModelsOutcome::Selected);
        assert_eq!(state.selected, ["b", "c"]);
        assert_eq!(state.model, "b");
    }

    #[test]
    fn keeps_the_previous_default_if_still_selected() {
        let (state, _, _) = select(&["1-3"], previous(&["c"], Some("c")));

        assert_eq!(state.model, "c");

        let (state, _, _) = select(&["1-2"], previous(&["c"], Some("c")));

        assert_eq!(state.model, "a");
    }

    #[test]
    fn marks_and_keeps_the_previous_models_still_available_on_empty_input() {
        let (state, outcome, env) = select(&[""], previous(&["d", "gone", "b"], Some("d")));

        assert_eq!(outcome, SelectModelsOutcome::Selected);
        assert_eq!(state.selected, ["b", "d"]);
        assert_eq!(state.model, "d");
        assert!(env.printed.contains(&"  2. b *".to_string()));
        assert!(env.printed.contains(&"  1. a".to_string()));
    }

    #[test]
    fn empty_input_is_invalid_when_no_previous_model_is_available() {
        let (state, outcome, env) = select(&[""], previous(&["gone"], Some("gone")));

        assert_eq!(outcome, SelectModelsOutcome::Invalid);
        assert!(state.selected.is_empty());
        assert_eq!(env.last_printed(), "Error: pick at least one model.");
    }

    #[test]
    fn out_of_range_input_is_invalid() {
        let (_, outcome, env) = select(&["9"], Previous::default());

        assert_eq!(outcome, SelectModelsOutcome::Invalid);
        assert_eq!(
            env.last_printed(),
            "Error: \"9\" is not a model number from 1 to 4."
        );
    }

    #[test]
    fn cancels_at_end_of_input() {
        let (state, outcome, _) = select(&[], Previous::default());

        assert_eq!(outcome, SelectModelsOutcome::Cancelled);
        assert_eq!(state.error.as_deref(), Some("No model was selected."));
    }
}
