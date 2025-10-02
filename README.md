# Foorest-ProtoType

This is a LSP (Language Server Protocal) prototype built based on [markdown-oxide](https://github.com/Feel-ix-343/markdown-oxide) to:

+ Get myself a basic understanding of LSP;
+ **Only** provide backlinks for text files (with `.test` extension).

It differs from [markdown-oxide](https://github.com/Feel-ix-343/markdown-oxide) mainly in:

+ Only support `[[...]]` and `((...))` styled links (see [Grammar](#grammar) for details), any codes not related to this are removed;
+ Some codes modified to be clearer to me:
    + Some `struct`s and `enum`s in source code renamed, e.g. `Reference` and `Referenceable` are now `Knot` and `KnotAble`;
    + Some codes (mainly the [`Completer`](./src/completion/) part) refactored. Files in [`Vault`](./src/vault/) are splitted.

## Grammar

This LSP only supports files with `.test` extension, and only recognize links with the following formats:

| **Link Type**    | **Data in Source Code** | **Full Form**              | **Short Form**           |
|:----------------:|:-----------------------:|:--------------------------:|:------------------------:|
| **To File**      | `Knot::ToMyFile`        | `[[f\|`*`file_name`*`]]`   | `[[`*`file_name`*`]]`    |
| **To Text**      | `Knot::ToAnchor`        | `[[d\|`*`anchor_name`*`]]` | `((`*`anchor_name`*`))`  |
| **Text to Link** | `struct Anchor`         | `[[j\|`*`anchor_name`*`]]` | `((:`*`anchor_name`*`))` |

## License

Most codes in this repo come from [markdown-oxide](https://github.com/Feel-ix-343/markdown-oxide), see [markdown-oxide](https://github.com/Feel-ix-343/markdown-oxide) and [its license](https://github.com/Feel-ix-343/markdown-oxide?tab=Apache-2.0-1-ov-file#readme)!