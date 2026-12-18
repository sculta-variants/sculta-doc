{
  description = "sculta-doc — Pure-Rust Typst + Frame-tree structural linter";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "aarch64-darwin" "x86_64-darwin" "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});
    in
    {
      devShells = forAllSystems (system: pkgs:
        let
          isDarwin = pkgs.stdenv.hostPlatform.isDarwin;
          isLinux = pkgs.stdenv.hostPlatform.isLinux;
        in
        {
          default = pkgs.mkShell {
            name = "sculta-doc-dev";

            packages = with pkgs; [
              rustc
              cargo
              clippy
              rustfmt
              rust-analyzer
              cargo-nextest
              pkg-config
              poppler-utils
              git
              ripgrep
              jq
            ] ++ pkgs.lib.optionals isLinux (with pkgs; [
              fontconfig
              freetype
              openssl
            ]);

            shellHook = pkgs.lib.optionalString isDarwin ''
              export CARGO_HTTP_MULTIPLEXING=false
            '';
          };
        });
    };
}
