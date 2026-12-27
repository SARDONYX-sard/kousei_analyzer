import * as path from "node:path";
import * as vscode from "vscode";
import { LanguageClient, type LanguageClientOptions, type ServerOptions, State } from "vscode-languageclient/node";

import { languages, serverPath, serverSettings } from "./settings";
import { state } from "./state";
import { hideStopped, showStopped } from "./statusBar";

/** What belongs to the current client: disposed with it. */
let clientDisposables: vscode.Disposable[] = [];

/** The last start, stop or restart: they run one after the other. */
let queue: Promise<void> = Promise.resolve();

function enqueue(action: () => Promise<void>): Promise<void> {
  queue = queue.then(action).catch((error) => state.output?.error(String(error)));
  return queue;
}

/** `kousei.server.path`, else the server in the VSIX. */
function serverCommand(context: vscode.ExtensionContext): string {
  const exe = process.platform === "win32" ? "kousei_analyzer.exe" : "kousei_analyzer";
  return serverPath() || context.asAbsolutePath(path.join("build", exe));
}

async function launch(context: vscode.ExtensionContext): Promise<void> {
  const command = serverCommand(context);
  const serverOptions: ServerOptions = {
    run: { command },
    debug: { command, options: { env: { ...process.env, RUST_LOG: "debug" } } },
  };
  const watcher = vscode.workspace.createFileSystemWatcher("**/kousei.toml");
  const clientOptions: LanguageClientOptions = {
    documentSelector: languages().flatMap((language) => [
      { scheme: "file", language },
      { scheme: "untitled", language },
    ]),
    // Read at each start: the client starts a crashed server again by itself, a few times.
    initializationOptions: serverSettings,
    outputChannel: state.output,
    synchronize: { fileEvents: watcher },
  };

  const client = new LanguageClient("kousei", "Kousei Analyzer", serverOptions, clientOptions);
  state.client = client;
  clientDisposables.push(
    watcher,
    client.onDidChangeState(({ newState }) => {
      if (newState === State.Running) hideStopped();
      else if (newState === State.Stopped) showStopped("crashed");
    }),
  );

  try {
    await client.start();
  } catch (error) {
    state.output?.error(`${command}: ${String(error)}`);
    showStopped("crashed");
    void vscode.window.showErrorMessage(`校正サーバーを起動できません: ${command}`);
  }
}

/** Stops the server and forgets its client, in any state: running, crashed, not started, or hanging. */
async function disposeClient(): Promise<void> {
  const client = state.client;
  state.client = undefined;
  // First, so that the stop does not look like a crash.
  for (const disposable of clientDisposables.splice(0)) disposable.dispose();

  try {
    // A client cannot be stopped while it starts.
    if (client?.state === State.Starting) await client.start().catch(() => undefined);
    // Takes the diagnostics away too, and kills a process that does not answer.
    await client?.dispose();
  } catch (error) {
    // It had crashed, or was killed: stopped all the same.
    state.output?.warn(`The server did not stop normally: ${String(error)}`);
  }
}

/** `kousei.restartServer`, and the first start: a new process, which proofreads all open documents. */
export function restartServer(context: vscode.ExtensionContext): Promise<void> {
  return enqueue(async () => {
    await disposeClient();
    await launch(context);
  });
}

/** `kousei.stopServer` */
export function stopServer(): Promise<void> {
  return enqueue(async () => {
    await disposeClient();
    showStopped("byUser");
  });
}

/** Tells the running server that the settings have changed. */
export async function sendSettings(): Promise<void> {
  if (state.client?.isRunning()) {
    await state.client.sendNotification("workspace/didChangeConfiguration", { settings: serverSettings() });
  }
}
