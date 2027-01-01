//! What someone else wrote stays as it is, whatever the island speaks. It's all one test,
//! as every test in a file shares the language.

use island::keys::Shortcut;
use island::lang::{Speech, say_with};
use island::loads::sized;
use island::talk::{Question, Said, how_it_ended};
use island::tasks::{News, State, Tasks};
use island::turn::told;

#[test]
fn only_its_own_words_are_translated() {
    Speech::German.speak(true);
    let question = |title: &str, answers: &[&str], ours, known| Question {
        title: title.into(),
        answers: answers.iter().map(|a| a.to_string()).collect(),
        ours,
        known,
        ..Question::default()
    };
    let shown = |q: &Question| q.shown().map(|a| a.into_owned()).collect::<Vec<String>>();

    // what a chat lets you choose from, and the one that's always there
    let most = "Merge all of them once every check is green";
    let answers = [most, "Allow", "In the terminal"];
    let q = question("Claude has a question, in 2 of 3", &answers, true, 1);
    assert_eq!(shown(&q), [most, "Allow", "Im Terminal"]);
    assert_eq!(q.heading(), "Claude hat eine Frage, in 2 of 3");
    // whoever hears it knows that as well
    let Some(Said::Ask(heard)) = Said::read(&Said::Ask(q.clone()).write()) else { panic!() };
    assert_eq!((heard.heading(), shown(&heard)), (q.heading(), shown(&q)));

    let q = question("Claude has a question (1 of 2), in shop", &["Allow", "Deny"], true, 2);
    assert_eq!(shown(&q), ["Erlauben", "Ablehnen"]);
    assert_eq!(q.heading(), "Claude hat eine Frage (1 von 2), in shop");

    // one from a script
    let q = question("2 of 3 is done", &["Allow", "1 of 2"], false, 0);
    assert_eq!(shown(&q), ["Allow", "1 of 2"]);
    assert_eq!(q.heading(), "2 of 3 is done");

    let mut tasks = Tasks::default();
    let news = |state| News {
        id: "a".into(),
        title: "1 of 2".into(),
        about: "Running echo 1 of 2".into(),
        state,
        ..News::default()
    };
    tasks.hear(news(State::Busy), 0.0);
    let face = tasks.get("a").unwrap().face(0.0);
    assert_eq!((face.title.as_str(), face.words.as_str()), ("1 of 2", "1 of 2"));
    assert_eq!(face.about, "Führt echo 1 of 2 aus");
    tasks.hear(news(State::Waiting), 1.0);
    assert_eq!(tasks.get("a").unwrap().face(1.0).words, "1 of 2 braucht dich");

    assert_eq!(told("Making a plan for 1 of 2"), "Making a plan for 1 of 2");
    assert_eq!(how_it_ended("1 of 2 is done"), "1 of 2 ist fertig");
    assert_eq!(how_it_ended("1 of 2 failed"), "1 of 2 hat nicht geklappt");
    assert_eq!(say_with("Open in {}", "1 of 2"), "In 1 of 2 öffnen");

    // numbers and keys are shown in its language, but keys are saved as ever
    assert_eq!(sized(2_400_000), "2,4 MB");
    let keys = Shortcut::parse("Ctrl + Shift + Left").unwrap();
    assert_eq!(keys.shown(), "Strg + Umschalt + Links");
    assert_eq!(keys.write(), "Ctrl + Shift + Left");
}
