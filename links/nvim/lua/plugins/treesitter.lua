-- Parsers for languages LazyVim's extras do not install.
return {
  "nvim-treesitter/nvim-treesitter",
  opts = {
    ensure_installed = { "odin" },
  },
}
