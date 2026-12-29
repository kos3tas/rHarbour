// Starts `rharbour lsp` for the editor and `rharbour dap` as the debug adapter.
const vscode = require("vscode");
const { Client } = require("./client");

const CURRENT_FILE = {
  name: "rHarbour: current file",
  type: "rharbour",
  request: "launch",
  program: "${file}",
};

let client = null;

// The setting rharbour.path, where ${workspaceFolder} stands for the folder.
function programPath(settings, folder) {
  const folders = vscode.workspace.workspaceFolders || [];
  const root = folder || folders[0];
  const path = settings.get("path") || "rharbour";
  return root ? path.split("${workspaceFolder}").join(root.uri.fsPath) : path;
}

function startClient(log) {
  const settings = vscode.workspace.getConfiguration("rharbour");
  const options = {};
  for (const name of ["includePaths", "defines", "sourceCodepage", "unknownFunctions"]) {
    options[name] = settings.get(name);
  }
  client = new Client(programPath(settings), options, log);
}

function activate(context) {
  const log = vscode.window.createOutputChannel("rHarbour");
  startClient(log);
  context.subscriptions.push(
    log,
    vscode.workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration("rharbour")) {
        await client.dispose();
        startClient(log);
      }
    }),
  );
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory("rharbour", {
      createDebugAdapterDescriptor(session) {
        const settings = vscode.workspace.getConfiguration("rharbour", session.workspaceFolder);
        const program = programPath(settings, session.workspaceFolder);
        return new vscode.DebugAdapterExecutable(program, ["dap"]);
      },
    }),
    vscode.debug.registerDebugConfigurationProvider("rharbour", {
      resolveDebugConfiguration(_folder, configuration) {
        // F5 without launch.json.
        const empty = !configuration.type && !configuration.request && !configuration.name;
        return empty ? { ...CURRENT_FILE } : configuration;
      },
    }),
    vscode.debug.registerDebugConfigurationProvider(
      "rharbour",
      { provideDebugConfigurations: () => [{ ...CURRENT_FILE }] },
      vscode.DebugConfigurationProviderTriggerKind.Dynamic,
    ),
  );
}

module.exports = { activate, deactivate: () => client && client.dispose() };
