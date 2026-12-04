# Docs for AI assistants

The documentation is also available in forms that AI coding assistants can read. They show the
latest release.

## llms.txt

- [`https://github.com/sundarshahi/pdfblaze/llms.txt`](https://github.com/sundarshahi/pdfblaze/llms.txt): a list of all
  pages with a short description and a link to the Markdown of each.
- [`https://github.com/sundarshahi/pdfblaze/llms-full.txt`](https://github.com/sundarshahi/pdfblaze/llms-full.txt): all
  pages as Markdown in one file.

Every page is also available as Markdown: add `.md` to its address, for example
`https://github.com/sundarshahi/pdfblaze/blob/main/docs/getting-started.md.md`.

## MCP server

`https://github.com/sundarshahi/pdfblaze/blob/main/docs/mcp.md` is an MCP server over Streamable HTTP, without
authentication. Its tools search the documentation (`search_docs`), read a page or one of its
sections (`get_page`) and list the pages (`list_pages`).

In Claude Code:

```sh
claude mcp add --transport http pdfblaze-docs https://github.com/sundarshahi/pdfblaze/blob/main/docs/mcp.md
```

In other clients, add `https://github.com/sundarshahi/pdfblaze/blob/main/docs/mcp.md` as a remote MCP server over HTTP.
