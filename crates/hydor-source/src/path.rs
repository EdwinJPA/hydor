//! Packs in a local folder.

use std::fs::{self, DirEntry, File};
use std::io::{self, Read};
use std::path::Path;

use hydor_core::diagnostic::{Code, Diagnostic, Diagnostics, Findings, Location};
use hydor_core::id::RelPath;
use hydor_core::pack::{self, Limits, MANIFEST_FILE, MAX_DEPTH, PackTree, RESOURCE_FOLDERS};

/// A file or folder of a pack cannot be read.
pub const IO: Code = Code::new("source.io");

/// Every code of this module.
pub const CODES: &[Code] = &[IO];

/// Reads the pack in a folder. `label` is that folder as the user wrote it.
///
/// Only `hydor-pack.toml` and the folders of resources are read.
///
/// # Errors
///
/// Fails if the pack has links, paths that are not portable or too much content.
pub fn read_path_pack(root: &Path, label: &str, limits: &Limits) -> Result<PackTree, Diagnostics> {
    let label = label.trim_end_matches(['/', '\\']).replace('\\', "/");
    let mut reader = Reader {
        root,
        label: &label,
        limits,
        bytes: 0,
        entries: 0,
        files: Vec::new(),
        findings: Findings::default(),
    };
    for entry in [MANIFEST_FILE].iter().chain(RESOURCE_FOLDERS) {
        if let Err(error) = reader.read(entry) {
            reader.findings.push(error);
            break;
        }
    }
    let Reader {
        files, findings, ..
    } = reader;
    findings.into_result(Some(()))?;
    PackTree::new(label, files)
}

struct Reader<'a> {
    root: &'a Path,
    label: &'a str,
    limits: &'a Limits,
    bytes: u64,
    entries: usize,
    files: Vec<(RelPath, Vec<u8>)>,
    findings: Findings,
}

impl Reader<'_> {
    fn read(&mut self, path: &str) -> Result<(), Diagnostic> {
        let full = self.root.join(path);
        let kind = match fs::symlink_metadata(&full) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(self.io_error(path, &error)),
        };
        if kind.is_symlink() {
            self.findings.push(
                Diagnostic::error(
                    pack::SYMLINK,
                    "el pack contiene un enlace simbólico",
                    "sustitúyelo por una copia del archivo o de la carpeta",
                )
                .at(self.at(path)),
            );
            return Ok(());
        }
        self.entries += 1;
        if self.entries > self.limits.files {
            let limit = format!("más de {} archivos y carpetas", self.limits.files);
            return Err(self.over_limit("el pack", &limit, self.label));
        }
        if kind.is_dir() {
            return self.read_folder(path, &full);
        }
        if !kind.is_file() {
            self.findings.push(
                Diagnostic::error(
                    pack::UNEXPECTED_FILE,
                    "no es un archivo normal ni una carpeta",
                    "sácalo del pack",
                )
                .at(self.at(path)),
            );
            return Ok(());
        }
        match RelPath::parse(path) {
            Ok(valid) => {
                let bytes = self.read_file(path, &full)?;
                self.files.push((valid, bytes));
            }
            Err(error) => self
                .findings
                .push(pack::path_error(self.label, path, error)),
        }
        Ok(())
    }

    fn read_folder(&mut self, path: &str, full: &Path) -> Result<(), Diagnostic> {
        if path.split('/').count() > MAX_DEPTH {
            let limit = format!("más de {MAX_DEPTH} niveles de carpetas");
            let file = format!("{}/{path}", self.label);
            return Err(self.over_limit("el pack", &limit, &file));
        }
        let entries = fs::read_dir(full).and_then(Iterator::collect::<io::Result<Vec<_>>>);
        let mut entries = entries.map_err(|error| self.io_error(path, &error))?;
        entries.sort_by_key(DirEntry::file_name);
        for entry in entries {
            match entry.file_name().to_str() {
                Some(name) => self.read(&format!("{path}/{name}"))?,
                None => {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let path = format!("{path}/{name}");
                    self.findings.push(
                        Diagnostic::error(
                            pack::INVALID_PATH,
                            "el nombre del archivo no es texto válido",
                            "cambia el nombre del archivo en el pack",
                        )
                        .at(self.at(&path)),
                    );
                }
            }
        }
        Ok(())
    }

    fn read_file(&mut self, path: &str, full: &Path) -> Result<Vec<u8>, Diagnostic> {
        let limit = self.limits.file_bytes;
        let mut bytes = Vec::new();
        File::open(full)
            .and_then(|file| {
                if file.metadata()?.len() > limit {
                    return Ok(limit + 1);
                }
                let read = file.take(limit + 1).read_to_end(&mut bytes)?;
                Ok(read as u64)
            })
            .map_err(|error| self.io_error(path, &error))
            .and_then(|size| {
                if size > limit {
                    let file = format!("{}/{path}", self.label);
                    return Err(self.over_limit("el archivo", &describe(limit), &file));
                }
                self.bytes += size;
                if self.bytes > self.limits.pack_bytes {
                    let limit = describe(self.limits.pack_bytes);
                    return Err(self.over_limit("el pack", &limit, self.label));
                }
                Ok(())
            })?;
        Ok(bytes)
    }

    fn at(&self, path: &str) -> Location {
        Location::start(format!("{}/{path}", self.label))
    }

    fn over_limit(&self, what: &str, limit: &str, file: &str) -> Diagnostic {
        Diagnostic::error(
            pack::LIMIT_EXCEEDED,
            format!("{what} tiene {limit}"),
            "saca del pack lo que no sea un recurso o divídelo en varios",
        )
        .at(Location::start(file))
    }

    fn io_error(&self, path: &str, error: &io::Error) -> Diagnostic {
        Diagnostic::error(
            IO,
            format!("no se puede leer: {error}"),
            "comprueba que existe y que tienes permiso para leerlo",
        )
        .at(self.at(path))
    }
}

fn describe(bytes: u64) -> String {
    format!("más de {} MiB", bytes / (1024 * 1024))
}
