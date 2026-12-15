use mercs_campaign::{
    authored,
    progression::{ResourceSource, load_definition},
    records::{authored_text, dispatch_placeholder, push_dispatch},
};
use mercs_shell::archive::Archive;

#[test]
#[ignore = "needs MERCS_PRJ"]
fn titanium_dispatches_keep_every_real_field() {
    let archive =
        Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
    let expected = "bet2cam1 bet4cam1 betwcam1 betycam1 gra1cam1 gra2cam1 iva1cam1 iva2cam1
        iva4cam1 lut1cam1 lut2cam1 lut3cam1 lut4cam1 lut5cam1 lut6cam1 mcc1cam1
        mcc2cam1 mcc3cam1 mcc5cam1 mcc6cam1 novice12 novice13 novice15 novice16
        novice18 novice19 novice21 novice22 novice24 novice25 novice27 novice28
        novice30 novice31 novice33 novice34 novice35 novice36 out1cam1 out2cam1
        sig1cam1 sig2cam1 sig5cam1 sol1cam1 sol2cam1 sol4cam1 tra1cam1 tra2cam1
        tra3cam1 trawcam1 traxcam1 traycam1 wol1cam1 wol2cam1 wol4cam1";
    let mut found = Vec::new();
    let mut omitted = 0;
    for id in expected.split_whitespace() {
        let def = archive.definition(id).unwrap();
        let news = authored_text(&authored::decode(&def.news), "Pilot");
        assert!(dispatch_placeholder(&news), "{id}: {news:?}");
        let contract = load_definition(id, &archive).unwrap();
        let mut mail = Vec::new();
        push_dispatch(&mut mail, &contract, "Pilot");
        let body = authored_text(&contract.body_text, "Pilot");
        if dispatch_placeholder(&body) || body.is_empty() {
            assert!(mail.is_empty());
            omitted += 1;
        } else {
            assert_eq!(mail.len(), 1);
            assert!(!mail[0].read);
            assert!(mail[0].news.is_empty());
            assert_eq!(mail[0].body, body);
        }
        println!(
            "{id} {} NEWS removed, retained contract={}",
            contract.scenario,
            !mail.is_empty()
        );
        found.push(id);
    }
    assert_eq!((found.len(), omitted), (55, 24));
}
