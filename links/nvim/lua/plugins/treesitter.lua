-- Parsers this config relies on, listed here so they are installed even if
-- LazyVim's defaults or language extras stop pulling them in.
return {
  "nvim-treesitter/nvim-treesitter",
  opts = {
    ensure_installed = {
      "odin",
      "rust",
      "php",
      "php_only",
      "phpdoc",
      "javascript",
      "jsdoc",
      "typescript",
      "tsx",
      "go",
      "gomod",
      "gosum",
      "gowork",
    },
  },
}
