{ pkgs ? import <nixpkgs> {} }:

let
  # Installs standard dev tools alongside the compiler
  rustEnv = with pkgs; [
    cargo
    rustc
    rustfmt
    clippy
    rust-analyzer

    gcc
  ];
in
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    pkg-config
  ];

  buildInputs = with pkgs; [
    openssl
  ] ++ rustEnv;

  # Tells rust-analyzer where to find the source code
  RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
}
