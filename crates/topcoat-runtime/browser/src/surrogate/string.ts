import type { AttributeValueViewParts, NodeViewParts } from "../dom/view";
import { Bool } from "./bool";
import { Integer, serverUsizeType } from "./integer";

const TEXT_ENCODER = new TextEncoder();

// Rust trims Unicode White_Space. JavaScript's trim uses a different set,
// removing U+FEFF and keeping U+0085 where Rust does the opposite.
const WHITE_SPACE =
	"\\t\\n\\v\\f\\r \\u0085\\u00A0\\u1680\\u2000-\\u200A\\u2028\\u2029\\u202F\\u205F\\u3000";
const TRIM_START = new RegExp(`^[${WHITE_SPACE}]+`, "u");
const TRIM_END = new RegExp(`[${WHITE_SPACE}]+$`, "u");

// Rust's `Debug` for `str` uses `char::escape_debug` with double quotes
// escaped. ASCII printable characters and the two halfwidth katakana sound
// marks stay bare; control, private-use, whitespace, grapheme-extended,
// default-ignorable and unassigned code points are escaped, using the special
// escapes below or `\u{...}`.
const ESCAPE_DEBUG =
	/[\p{C}\p{White_Space}\p{Grapheme_Extend}\p{Default_Ignorable_Code_Point}]/u;

export function debugString(v: string): string {
	let out = '"';
	for (const ch of v) {
		switch (ch) {
			case "\0":
				out += "\\0";
				break;
			case "\t":
				out += "\\t";
				break;
			case "\n":
				out += "\\n";
				break;
			case "\r":
				out += "\\r";
				break;
			case '"':
				out += '\\"';
				break;
			case "\\":
				out += "\\\\";
				break;
			default: {
				const cp = ch.codePointAt(0) as number;
				if ((cp >= 0x20 && cp <= 0x7e) || cp === 0xff9e || cp === 0xff9f) {
					out += ch;
				} else {
					out += ESCAPE_DEBUG.test(ch) ? `\\u{${cp.toString(16)}}` : ch;
				}
			}
		}
	}
	return `${out}"`;
}

// Compare Unicode code points to match Rust's UTF-8 ordering. JavaScript's
// UTF-16 ordering differs for characters represented by surrogate pairs.
function compare(a: string, b: string): number {
	const left = a[Symbol.iterator]();
	const right = b[Symbol.iterator]();
	for (;;) {
		const x = left.next();
		const y = right.next();
		// A string that ran out is a prefix of the other, so it sorts first.
		if (x.done || y.done) return Number(y.done) - Number(x.done);
		if (x.value !== y.value) {
			return (
				(x.value.codePointAt(0) as number) - (y.value.codePointAt(0) as number)
			);
		}
	}
}

export class Str implements AttributeValueViewParts, NodeViewParts {
	constructor(protected readonly v: string) {}

	eq(other: Str): Bool {
		return new Bool(this.v === other.v);
	}

	ne(other: Str): Bool {
		return new Bool(this.v !== other.v);
	}

	gt(other: Str): Bool {
		return new Bool(compare(this.v, other.v) > 0);
	}

	lt(other: Str): Bool {
		return new Bool(compare(this.v, other.v) < 0);
	}

	ge(other: Str): Bool {
		return new Bool(compare(this.v, other.v) >= 0);
	}

	le(other: Str): Bool {
		return new Bool(compare(this.v, other.v) <= 0);
	}

	to_owned(): String {
		return new String(this.v);
	}

	is_empty(): Bool {
		return new Bool(this.v.length === 0);
	}

	len(): Integer {
		return new Integer(
			BigInt(TEXT_ENCODER.encode(this.v).length),
			serverUsizeType(),
		);
	}

	trim(): Str {
		return new Str(this.v.replace(TRIM_START, "").replace(TRIM_END, ""));
	}

	trim_start(): Str {
		return new Str(this.v.replace(TRIM_START, ""));
	}

	trim_end(): Str {
		return new Str(this.v.replace(TRIM_END, ""));
	}

	starts_with(other: Str): Bool {
		return new Bool(this.v.startsWith(other.v));
	}

	ends_with(other: Str): Bool {
		return new Bool(this.v.endsWith(other.v));
	}

	contains(other: Str): Bool {
		return new Bool(this.v.includes(other.v));
	}

	isAttributePresent(): boolean {
		return true;
	}

	toAttributeValue(): string {
		return this.v;
	}

	toNodeText(): string {
		return this.v;
	}

	dehydrate(): string {
		return this.v;
	}

	debug(): string {
		return debugString(this.v);
	}

	toString(): string {
		return this.v.toString();
	}
}

// biome-ignore lint/suspicious/noShadowRestrictedNames: Surrogate type
export class String extends Str {
	// Return the borrowed form. Returning `this` would let repeated
	// dereferencing loop forever.
	deref(): Str {
		return new Str(this.v);
	}

	clone(): String {
		return new String(this.v);
	}

	dehydrate(): string {
		return this.v;
	}
}
