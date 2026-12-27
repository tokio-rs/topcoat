import { expect, it } from "vitest";

import { Bool } from "./bool";
import { F64 } from "./f64";
import { Integer, integerType } from "./integer";
import { Result } from "./result";
import { String as RuntimeString, Str } from "./string";

// The panic text below is what Rust's std prints for the same call. The error
// or ok payload is formatted with Debug, not Display.
function panicMessage(f: () => unknown): string {
	try {
		f();
	} catch (error) {
		return (error as Error).message;
	}
	throw new Error("expected a panic");
}

it("uses the std unwrap and unwrap_err messages", () => {
	expect(
		panicMessage(() =>
			Result.from_err<never, Integer>(
				new Integer(7n, integerType("i64", 64)),
			).unwrap(),
		),
	).toBe("called `Result::unwrap()` on an `Err` value: 7");
	expect(panicMessage(() => Result.from_ok(true).unwrap_err())).toBe(
		"called `Result::unwrap_err()` on an `Ok` value: true",
	);
});

it("returns the matching payload without panicking", () => {
	expect(Result.from_ok(7).unwrap()).toBe(7);
	expect(Result.from_err("boom").unwrap_err()).toBe("boom");
	expect(Result.from_ok(7).expect(new Str("unused"))).toBe(7);
	expect(Result.from_err("boom").expect_err(new Str("unused"))).toBe("boom");
});

it("formats f64 payloads with Debug", () => {
	const message = (v: number) =>
		panicMessage(() => Result.from_err<never, F64>(new F64(v)).unwrap());

	expect(message(1)).toBe("called `Result::unwrap()` on an `Err` value: 1.0");
	expect(message(1.5e-8)).toBe(
		"called `Result::unwrap()` on an `Err` value: 1.5e-8",
	);
	expect(message(1e16)).toBe(
		"called `Result::unwrap()` on an `Err` value: 1e16",
	);
	expect(message(-0)).toBe("called `Result::unwrap()` on an `Err` value: -0.0");
	expect(message(9999999999999998)).toBe(
		"called `Result::unwrap()` on an `Err` value: 9999999999999998.0",
	);
	// A raw JavaScript number is an f64 payload and takes the same formatting.
	expect(panicMessage(() => Result.from_err(1).unwrap())).toBe(
		"called `Result::unwrap()` on an `Err` value: 1.0",
	);
	expect(
		panicMessage(() => Result.from_err<never, F64>(new F64(1)).unwrap()),
	).toBe("called `Result::unwrap()` on an `Err` value: 1.0");
});

it("quotes and escapes Str payloads like Rust's Debug", () => {
	const message = (v: string) =>
		panicMessage(() =>
			Result.from_err<never, Str>(new Str(v)).expect(new Str("expect failed")),
		);

	expect(message("boom")).toBe('expect failed: "boom"');
	expect(message('a"b\\c\n\t\r\0\u{1}\u{7f}é')).toBe(
		'expect failed: "a\\"b\\\\c\\n\\t\\r\\0\\u{1}\\u{7f}é"',
	);
	expect(message("\u{301}\u{a0}\u{200b}😀漢 space")).toBe(
		'expect failed: "\\u{301}\\u{a0}\\u{200b}😀漢 space"',
	);
	expect(
		panicMessage(() =>
			Result.from_ok<RuntimeString, never>(new RuntimeString("ok")).expect_err(
				new Str("expect failed"),
			),
		),
	).toBe('expect failed: "ok"');
});

it("escapes raw string payloads instead of using JSON.stringify", () => {
	expect(
		panicMessage(() =>
			Result.from_err<never, string>("\u{1}").expect(new Str("expect failed")),
		),
	).toBe('expect failed: "\\u{1}"');
});

it("leaves integer and bool payloads as std's Debug writes them", () => {
	expect(
		panicMessage(() =>
			Result.from_ok<Bool, never>(new Bool(false)).unwrap_err(),
		),
	).toBe("called `Result::unwrap_err()` on an `Ok` value: false");
});
