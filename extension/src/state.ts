import type * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";

/** State shared by the modules of the extension. */
export const state: {
  output?: vscode.LogOutputChannel;
  client?: LanguageClient;
} = {};
