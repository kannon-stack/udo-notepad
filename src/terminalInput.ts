type Action = { type: "send" | "echo" | "run"; text: string };

export class TerminalInput {
  // Never keep a copy of ordinary shell input (including passwords).
  private prefix = "";
  private shell = false;

  accept(data: string): Action[] {
    const actions: Action[] = [];
    const emit = (type: Action["type"], text: string) => {
      const last = actions[actions.length - 1];
      if (type !== "run" && last?.type === type) last.text += text;
      else actions.push({ type, text });
    };
    // Leave terminal protocol replies and ordinary bracketed pastes intact.
    if (data.startsWith("\x1b")) {
      const paste = /^\x1b\[200~(\$udo(?: [^\r\n]*)?)\x1b\[201~$/.exec(data);
      if (!this.shell && !this.prefix && paste) data = paste[1];
      else return [{ type: "send", text: data }];
    }
    for (const ch of data.replace(/\r\n/g, "\r")) {
      const end = ch === "\r" || ch === "\n";
      const cancel = ch === "\x03" || ch === "\x15";
      if (this.shell) {
        emit("send", ch);
        if (end || cancel) this.shell = false;
        continue;
      }
      const local = this.prefix.startsWith("$udo ");
      if (this.prefix && cancel) {
        this.prefix = "";
        emit("echo", "^C\r\n");
      } else if (this.prefix && (ch === "\x7f" || ch === "\b")) {
        if (local) emit("echo", this.prefix.length === 5 ? "\b \b".repeat(5) : "\b \b");
        this.prefix = this.prefix.slice(0, -1);
      } else if (end && (local || this.prefix === "$udo")) {
        emit("echo", local ? "\r\n" : "$udo\r\n");
        emit("run", this.prefix.trim());
        this.prefix = "";
      } else if (local) {
        if (ch >= " ") {
          this.prefix += ch;
          emit("echo", ch);
        }
      } else if ("$udo ".startsWith(this.prefix + ch)) {
        this.prefix += ch;
        if (this.prefix === "$udo ") emit("echo", this.prefix);
      } else {
        emit("send", this.prefix + ch);
        this.prefix = "";
        this.shell = !end && !cancel && ch >= " " && ch !== "\x7f";
      }
    }
    return actions;
  }
}
