import { expect, it } from "vitest";

import { Option } from "./option";
import { Str } from "./string";

// The panic text below is what Rust's std prints for the same call.
function panicMessage(f: () => unknown): string {
	try {
		f();
	} catch (error) {
		return (error as Error).message;
	}
	throw new Error("expected a panic");
}

it("names Option::unwrap in the panic for None", () => {
	expect(panicMessage(() => Option.none<number>().unwrap())).toBe(
		"called `Option::unwrap()` on a `None` value",
	);
});

it("returns the value from a present Option", () => {
	expect(Option.some(7).unwrap()).toBe(7);
	expect(Option.some("x").expect(new Str("unused"))).toBe("x");
});

it("uses expect's message unchanged when Option is None", () => {
	expect(panicMessage(() => Option.none().expect(new Str("missing")))).toBe(
		"missing",
	);
	expect(panicMessage(() => Option.none().expect("missing"))).toBe("missing");
});
