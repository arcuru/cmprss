#![cfg(all(feature = "gzip", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod gzip {
    use super::*;

    #[test]
    fn rejects_invalid_chunk_size() -> Result<(), Box<dyn std::error::Error>> {
        let input = roundtrip_input()?;
        let cwd = TempDir::new()?;
        let archive = cwd.child("test.txt.gz");

        command("gzip", &cwd)?
            .args(["--chunk-size", "k", "--ignore-pipes"])
            .arg(input.path())
            .arg(archive.path())
            .assert()
            .code(2)
            .stderr(predicate::str::contains(
                "invalid value 'k' for '--chunk-size",
            ))
            .stdout(predicate::str::is_empty());
        archive.assert(predicate::path::missing());
        Ok(())
    }

    #[test]
    fn alias_collision_checks_the_spelling_used() -> Result<(), Box<dyn std::error::Error>> {
        let cwd = TempDir::new()?;
        cwd.child("gz").write_binary(PAYLOAD)?;
        let archive = cwd.child("out.gz");

        std::process::Command::cargo_bin("cmprss")?
            .current_dir(&cwd)
            .args(["--ignore-pipes", "gz", "./gz", "out.gz"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("Ambiguous format argument 'gz'"))
            .stderr(predicate::str::contains("./gz"));
        archive.assert(predicate::path::missing());

        // An alias consumed as an option value is not the format token.
        std::process::Command::cargo_bin("cmprss")?
            .current_dir(&cwd)
            .args(["-i", "gz", "gzip", "--ignore-pipes", "./gz", "out.gz"])
            .assert()
            .success();
        command("gzip", &cwd)?
            .args(["--extract", "out.gz"])
            .assert()
            .success()
            .stdout(PAYLOAD);
        Ok(())
    }

    mod roundtrip {
        use super::*;

        #[test]
        fn concurrent_pipe() -> anyhow::Result<()> {
            use anyhow::{Context, bail, ensure};
            use rand::{Rng, SeedableRng, rngs::StdRng};
            use std::{
                io::{Read, Write},
                process::Child,
                thread,
                time::{Duration, Instant},
            };

            // Incompressible data also fills the inter-process pipe, not just stdin/stdout.
            let mut input = vec![0; 4 * 1024 * 1024];
            StdRng::seed_from_u64(42).fill_bytes(&mut input);
            let cwd = TempDir::new()?;
            let mut compress = command("gzip", &cwd)?;
            let mut extract = command("gzip", &cwd)?;
            let deadline = Instant::now() + Duration::from_secs(15);

            fn kill_and_reap(children: &mut [&mut Child]) {
                for child in &mut *children {
                    let _ = child.kill();
                }
                for child in children {
                    let _ = child.wait();
                }
            }

            let mut producer = compress
                .arg("--compress")
                .stdin(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .context("spawn gzip producer")?;
            let producer_output = producer.stdout.take().unwrap();
            let consumer = extract
                .arg("--extract")
                .stdin(Stdio::from(producer_output))
                .stderr(Stdio::inherit())
                .spawn();
            drop(extract); // Close the parent's copy of the inter-process pipe.
            let mut consumer = match consumer {
                Ok(child) => child,
                Err(error) => {
                    kill_and_reap(&mut [&mut producer]);
                    return Err(error).context("spawn gzip consumer");
                }
            };

            let mut stdin = producer.stdin.take().unwrap();
            let stdout = consumer.stdout.take().unwrap();
            thread::scope(|scope| {
                let run = || -> anyhow::Result<()> {
                    let payload = input.as_slice();
                    let feed = thread::Builder::new()
                        .spawn_scoped(scope, move || stdin.write_all(payload))?;
                    let drain = thread::Builder::new().spawn_scoped(scope, move || {
                        let mut output = Vec::new();
                        stdout
                            .take(payload.len() as u64 + 1)
                            .read_to_end(&mut output)?;
                        Ok::<_, std::io::Error>(output)
                    })?;

                    loop {
                        let produced = producer.try_wait().context("wait for gzip producer")?;
                        let consumed = consumer.try_wait().context("wait for gzip consumer")?;
                        for (stage, status) in [("producer", produced), ("consumer", consumed)] {
                            if let Some(status) = status {
                                ensure!(status.success(), "gzip {stage} failed: {status}");
                            }
                        }
                        if produced.is_some() && consumed.is_some() {
                            break;
                        }
                        if Instant::now() >= deadline {
                            bail!(
                                "gzip pipe exceeded deadline (producer: {produced:?}, consumer: {consumed:?})"
                            );
                        }
                        thread::sleep(Duration::from_millis(5));
                    }

                    feed.join()
                        .expect("gzip input thread panicked")
                        .context("write gzip stdin")?;
                    let output = drain
                        .join()
                        .expect("gzip output thread panicked")
                        .context("read gzip stdout")?;
                    assert_eq!(
                        output.len(),
                        payload.len(),
                        "wrong gzip pipeline output size"
                    );
                    if let Some(offset) = output.iter().zip(payload).position(|(a, b)| a != b) {
                        bail!("wrong gzip pipeline output byte at offset {offset}");
                    }
                    Ok(())
                };
                let result = run();
                if result.is_err() {
                    // Closing both child ends unblocks I/O before scope joins either thread.
                    kill_and_reap(&mut [&mut producer, &mut consumer]);
                }
                result
            })
        }

        /// Gzip roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.gz
        /// Extracting:  input = test.txt.gz, output = test.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss gzip test.txt.gz
        /// cmprss gzip --ignore-pipes --extract test.txt.gz
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.gz");
            archive.assert(predicate::path::missing());

            command("gzip", &cwd)?
                .arg("test.txt.gz")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("gzip", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Gzip roundtrip using filename inference
        /// Compressing: input = stdin, output = default filename (archive.gz)
        /// Extracting:  input = archive.gz, output = default filename (archive)
        ///
        /// ``` bash
        /// cat test.txt | cmprss gzip
        /// cmprss gzip --ignore-pipes --extract archive.gz
        /// ```
        #[test]
        fn inferred_output_filenames() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("archive.gz"); // default filename
            archive.assert(predicate::path::missing());

            command("gzip", &cwd)?
                .arg("--ignore-stdout")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("gzip", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("archive").assert(PAYLOAD);
            Ok(())
        }
    }
}
