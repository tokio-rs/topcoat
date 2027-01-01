use topcoat_runtime_coherence::coherent;

#[test]
fn branching() {
    for condition in [false, true] {
        coherent!(if condition { 1.0 } else { 2.0 });
        coherent!(if condition { "yes" } else { "no" });
        coherent!(if condition {
            1.0
        } else if !condition {
            2.0
        } else {
            3.0
        });
        coherent!(direct => if condition { "yes" } else { "no" });
    }
    let missing: Option<f64> = None;
    coherent!(if true { 1.0 } else { missing.unwrap() });
    coherent!(if false { missing.unwrap() } else { 1.0 });
}

#[test]
fn blocks_and_shadowing() {
    let value = 3.0;
    coherent!({
        let value = value + 1.0;
        value * 2.0
    });
    coherent!({
        let value = value + 1.0;
        let value = value * 2.0;
        value
    });
    coherent!({
        let inner = {
            let value = 9.0;
            value + 1.0
        };
        inner + value
    });
    coherent!(direct => { let value = value + 1.0; value * 2.0 });
}

#[test]
fn bounded_loops() {
    coherent!({
        while false {}
        3.0
    });
    coherent!({
        loop {
            break;
        }
        3.0
    });
}

#[test]
fn return_inside_if() {
    coherent!({
        if true {
            return 1.0;
        }
        2.0
    });
}

#[test]
fn break_inside_if_inside_loop() {
    coherent!({
        loop {
            if true {
                break;
            }
            break;
        }
        3.0
    });
}

#[test]
fn break_inside_if_inside_while() {
    coherent!({
        while true {
            if true {
                break;
            }
            break;
        }
        3.0
    });
}

#[test]
fn continue_inside_if_inside_loop() {
    coherent!({
        loop {
            if false {
                continue;
            }
            break;
        }
        3.0
    });
}

#[test]
fn continue_inside_if_inside_while() {
    coherent!({
        while true {
            if false {
                continue;
            }
            break;
        }
        3.0
    });
}

#[test]
fn statement_if_branch_value_is_discarded() {
    let condition = true;
    coherent!({
        if condition {
            1.0
        } else {
            3.0
        };
        2.0
    });
    let condition = false;
    coherent!({
        if condition {
            1.0
        } else {
            3.0
        };
        2.0
    });
}
