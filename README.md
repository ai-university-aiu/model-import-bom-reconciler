<h1 align="center">Model Import BOM Reconciler</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Checks that every module a saved model file imports is covered by a pinned version, and that a recorded scikit-learn version matches the pin, without ever loading the file.</strong></p>

---

## What is it?

A pickled model names the Python modules that must be imported when it is loaded, but usually not their versions. `model_import_bom_reconciler` reads those names from the bytes, maps each module to its package (for example `sklearn` to `scikit-learn`), and fails unless every one has an exact version in a `requirements.txt`, `poetry.lock`, `uv.lock` or CycloneDX bill of materials. BOM means Bill Of Materials, a list of the parts of a piece of software.

## Use

```
cargo build --release

model_import_bom_reconciler check --model model.pkl --lock requirements.txt
model_import_bom_reconciler check --model model.pkl --bom bom.json --output uncovered.json
model_import_bom_reconciler list_imports --model model.pkl
```

Other options: `--lock_format requirements|poetry|uv`, `--mapping file.json`, `--output_format json|text`, `--maximum_model_bytes`.

| Exit code | Meaning |
|---|---|
| 0 | every reference is covered and no recorded version differs |
| 1 | at least one reference is uncovered, or a recorded scikit-learn version differs |
| 2 | configuration or schema error |
| 3 | unreadable input or location, including a model that cannot be parsed |
| 4 | internal error |

Reasons for an uncovered reference: `unmapped_module`, `not_listed`, `not_pinned`, `main_module`, `dynamic_import`, `unresolved_import`.

## Recorded scikit-learn version

scikit-learn writes the version that saved a model into the file. It is compared with the exact `scikit-learn` pins, and a difference is reported as `version_differs` with both versions and the file:

```
version_differs: scikit-learn recorded 1.6.1, pinned 1.7.2, in model.pkl
```

A file with no recorded version, or a pin that is only a range, is reported as `not_checked` and does not fail on that account. Only scikit-learn is checked. A refused file (see below) gets no version check.

A mapping file adds your own rules:

```json
{"schema_version": "1", "mappings": {"mystery_library": ["mystery-library"]}, "first_party_modules": ["my_project"]}
```

## What it reads

Pickle protocols 0 to 5, several pickles in a row, ZIP containers (PyTorch) with `.pkl` members, and uncompressed joblib files.

## What it does not do

- It is **not a safety scanner**. A file that runs `os.system` imports only the standard library and passes.
- It checks the declared file only, never the installed environment, and resolves no dependency trees.
- Compressed joblib, old non-ZIP PyTorch files, ONNX, safetensors, GGUF and Keras files are refused. ZIP members not named `.pkl` or `.pickle` (including TorchScript code) are counted, not examined.
- A joblib file in which plain `pickle.load` could import something that joblib does not is **refused** (exit 3). Models with string column names stored first are read, but some real files are still refused: protocol 2 or 3 files with a string array first, and a dictionary whose first key is followed by a string array.
- Joblib arrays of a structured data type (decision trees, random forests, gradient boosting) are stepped over and read; one that holds Python objects, or is written without alignment padding (old joblib), is refused.
- An array description that is reused, holds an unexpected entry, or changes its data type in an unusual way is refused.
- A passing result is **not proof that a file is safe to load**. The reader imitates Python, joblib and NumPy, and gaps have been found before. Load only files you trust.
- A pickle whose last open frame does not end exactly where that pickle stops is refused: a real writer never produces one, and a difference is how an independent review found a hidden import.
- Reading a string array stored first assumes that no installed class, made with no arguments, gives back a non-empty text.

## Cloud storage (optional)

`cargo build --release --features cloud_storage` adds `gs://`, `s3://` and `abfss://` locations. Each platform uses its own standard credential search. The default build contains no cloud code.

| Platform | Read | Write | Tested against |
|---|---|---|---|
| Local files | tested | tested | Linux only |
| Amazon S3 | tested | tested | moto emulator only |
| Azure Blob Storage | tested | tested | Azurite emulator only |
| Google Cloud Storage | tested | **untested** | fake-gcs-server emulator only |

No real cloud was contacted. `STORAGE_EMULATOR_HOST` is for local emulators only: when set, no real Google credential is used and plain HTTP is allowed.

## Tests

`cargo test` runs 45 tests. `EMULATOR_TESTS=1 cargo test --all-features` runs 49 and needs moto on port 5001, fake-gcs-server on 4443 and Azurite on 10000.

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what it is, what it is not, and the prior-art record |
| [Specification](docs/2_Specification_v10.txt) | requirements |
| [Pseudocode](docs/3_Pseudocode_v8.txt) | algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v2.txt) | the parts |
| [Refinement](docs/5_Refinement_v10.txt) | test record and risks |
| [Completion](docs/6_Completion_v10.txt) | honest status |
| [Demonstration](docs/7_Demonstration_v3.txt) | how to show it |
| [Paper](paper/model_import_bom_reconciler_paper_v7.txt) | the announcing paper |

JSON schemas are in `schemas/`, conformance cases in `conformance/`. The family rules are in [CONSTITUTION.md](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).
