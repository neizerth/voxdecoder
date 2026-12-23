//! Coaching-meeting straddle fixture for mix-driven split.

use super::split_turns_by_mix;
use super::tests::turn;
use crate::meeting_artifact::MeetingTurn;

#[test]
fn straddling_vlad_turn_interleaves_spasibo_exchange() {
    // Real shape from coaching meeting: Vladimir's «Спасибо. Чтото мы
    // увиделись?» straddles two ~20s mix windows. It must attach to the
    // second window (greater overlap) so mix order can interleave:
    //   Николай: …хорошо!
    //   Владимир: Спасибо.
    //   Николай: Что, спасибо? Ты знаешь о чём я?
    //   Владимир: …увиделись
    //   Николай: Что мы увиделись. Отличная версия…
    let mix = vec![
        turn(
            "room",
            0.0,
            19.76,
            "Николай, привет! Привет, привет, привет! О, ты выздоровел. Видно меня? Да, видно.",
        ),
        turn(
            "room",
            19.92,
            39.96,
            "очень-очень хорошо! Спасибо. Что, спасибо? Ты знаешь о чём я?то мы увиделись. — Что мы увиделись. Отличная версия, да, и это тоже хорошо.",
        ),
    ];
    let participants = vec![
        turn(
            "Владимир",
            0.0,
            22.0,
            "Николай, привет! О, ты выздоровел! Привет, привет. Да, отлично.",
        ),
        turn("Владимир", 18.0, 42.0, "Спасибо. Чтото мы увиделись?"),
        turn(
            "Николай",
            0.0,
            18.16,
            "Привет, привет, привет. Тебя слышать и видеть. Видно меня? Да, видно. Ну, отлично. Так, очень-очень",
        ),
        turn(
            "Николай",
            18.52,
            38.72,
            "хорошо! Что, спасибо? Ты знаешь, о чём я? Что мы увиделись? Отличная версия, да, и это тоже хорошо.",
        ),
    ];
    let out = split_turns_by_mix(&participants, &mix);
    assert_spasibo_exchange(&out);
}

fn assert_spasibo_exchange(out: &[MeetingTurn]) {
    let exchange: Vec<&MeetingTurn> = out
        .iter()
        .filter(|t| {
            t.start_sec >= 19.0
                || t.text.to_lowercase().contains("спасибо")
                || t.text.to_lowercase().contains("увиделись")
                || t.text.to_lowercase().contains("отличная")
                || t.text.to_lowercase().contains("хорошо")
        })
        .collect();

    let vlad_spasibo = out.iter().position(|t| {
        t.speaker == "Владимир"
            && t.text.to_lowercase().contains("спасибо")
            && !t.text.to_lowercase().contains("увиделись")
    });
    let nik_question = out
        .iter()
        .position(|t| t.speaker == "Николай" && t.text.to_lowercase().contains("знаешь"));
    let vlad_echo = out
        .iter()
        .position(|t| t.speaker == "Владимир" && t.text.to_lowercase().contains("увиделись"));
    let nik_confirm = out.iter().position(|t| {
        t.speaker == "Николай"
            && t.text.to_lowercase().contains("увиделись")
            && (t.text.to_lowercase().contains("отличная")
                || t.text.to_lowercase().contains("что мы"))
    });

    let speakers: Vec<&str> = out.iter().map(|t| t.speaker.as_str()).collect();
    let texts: Vec<&str> = out.iter().map(|t| t.text.as_str()).collect();
    assert!(
        vlad_spasibo.is_some(),
        "expected short Владимир «Спасибо»; exchange={exchange:?} all texts={texts:?}"
    );
    assert!(
        nik_question.is_some(),
        "expected Николай «знаешь»; texts={texts:?}"
    );
    assert!(
        vlad_echo.is_some(),
        "expected Владимир «увиделись»; texts={texts:?}"
    );
    let vs = vlad_spasibo.unwrap();
    let nq = nik_question.unwrap();
    assert!(
        vs < nq,
        "Владимир Спасибо before Николай знаешь; speakers={speakers:?} texts={texts:?}"
    );
    if let (Some(ve), Some(nc)) = (vlad_echo, nik_confirm) {
        assert!(
            nq < ve && ve < nc,
            "order: nik question < vlad echo < nik confirm; speakers={speakers:?} texts={texts:?}"
        );
    } else if let Some(ve) = vlad_echo {
        assert!(
            nq < ve,
            "nik question before vlad echo; speakers={speakers:?} texts={texts:?}"
        );
    }
    assert!(
        out[vs].text.chars().count() < 25,
        "«Спасибо» must stay short, got {:?}",
        out[vs].text
    );
}
