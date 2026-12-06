Runtime support for Topcoat MDX.

Topcoat MDX compiles `.mdx` and `.md` files into `view!` nodes while your crate builds, so there is no parsing at runtime. This crate holds what the generated code refers to.

Most users reach all of this through the `mdx` module of the `topcoat` crate.
