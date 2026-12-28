// A small copy of yester that runs in the page, with the same output as the real
// one. It keeps notes in memory only.
const $ = id => document.getElementById(id);
const PROJECT = 'api';
const KINDS = ['note', 'todo', 'done', 'idea', 'til', 'decision'];
const PREFIX = { done: 'Finished: ', idea: 'Idea: ', til: 'Learned: ', decision: 'Decided: ' };
const HELP = `Try these:
  add fixed the login bug     write a note
  add -k decision use SQLite  record a decision
  todo review the PR          add a todo
  todo                        list open todos
  done review                 finish one, by words or number
  standup                     what to say this morning
  clear                       clear the screen`;

const pad = n => String(n).padStart(2, '0');
const isoDate = d => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const now = new Date();
const today = isoDate(now);
const yesterday = isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1));
const weekday = now.toLocaleDateString('en-GB', { weekday: 'long' });

const notes = [
  { date: yesterday, kind: 'note', text: 'found why logins time out: the token cache', tags: [] },
  { date: yesterday, kind: 'todo', text: 'review the billing PR', tags: [] }
];
const commits = [{ date: yesterday, text: 'Retry failed webhooks', hash: '9d3b532' }];

const labels = note => [`@${PROJECT}`, ...note.tags.map(tag => `#${tag}`)].join(' ');
const openTodos = () => notes.filter(note => note.kind === 'todo');
const todoLine = (note, index) => `${String(index + 1).padStart(3)}  ${note.text} ${labels(note)}  ${note.date}`;

function save(kind, words) {
  const note = { date: today, kind, text: '', tags: [] };
  const text = [];
  for (let i = 0; i < words.length; i++) {
    const next = words[i + 1];
    if (['-t', '--tag'].includes(words[i]) && next) note.tags.push(words[++i].replace(/^#+/, ''));
    else if (['-k', '--kind'].includes(words[i]) && kind === 'note' && next) {
      if (!KINDS.includes(next)) return `error: '${next}' is not a kind of note. Use ${KINDS.join(', ')}.`;
      note.kind = words[++i];
    } else text.push(words[i]);
  }
  note.text = text.join(' ').replace(/^(["'])(.*)\1$/, '$2');
  if (!note.text) return 'error: the note is empty, so nothing was saved';
  const time = new Date();
  note.time = `${pad(time.getHours())}:${pad(time.getMinutes())}`;
  if (note.kind === 'done') note.doneOn = today;
  notes.push(note);
  return `Saved ${note.kind}: ${note.text} ${labels(note)}`;
}

function done(words) {
  const open = openTodos();
  let found;
  if (words.length && words.every(word => /^\d+$/.test(word))) {
    const missing = words.find(word => !open[word - 1]);
    if (missing) return `error: there is no open todo ${missing}. Run \`yester todo\` to see them.`;
    found = [...new Set(words.map(word => open[word - 1]))];
  } else {
    const text = words.join(' ').toLowerCase();
    if (!text) return 'error: say which todo, for example: yester done review';
    found = open.filter(note => note.text.toLowerCase().includes(text));
    if (!found.length) return `error: no open todo contains '${text}'. Run \`yester todo\` to see them.`;
    if (found.length > 1) {
      const lines = found.map(note => todoLine(note, open.indexOf(note)));
      return `error: '${text}' matches ${found.length} todos. Use a number:\n${lines.join('\n')}`;
    }
  }
  for (const note of found) {
    note.kind = 'done';
    note.doneOn = today;
  }
  return found.map(note => `Done: ${note.text} ${labels(note)}`).join('\n');
}

function standup() {
  const parts = [['Yesterday', yesterday], ['Today', today]].map(([title, date]) => {
    const items = notes
      .filter(note => note.kind !== 'todo' && (note.doneOn ?? note.date) === date)
      .map(note => `  - ${PREFIX[note.kind] ?? ''}${note.text} (${PROJECT})`);
    for (const commit of commits.filter(commit => commit.date === date)) {
      items.push(`  - ${commit.text} (${PROJECT} ${commit.hash})`);
    }
    return items.length ? `${title}\n${items.join('\n')}` : '';
  });
  const open = openTodos();
  parts.push(open.length ? `Open todos\n${open.map(todoLine).join('\n')}` : 'No open todos.');
  return parts.filter(Boolean).join('\n\n');
}

function showToday() {
  const list = notes.filter(note => note.date === today).map(note => {
    const marker = note.kind === 'note' ? '' : `[${note.kind}] `;
    return `${note.time} ${marker}${labels(note)}\n  ${note.text}`;
  });
  return [weekday, ...(list.length ? list : ['Nothing written.'])].join('\n\n');
}

function run(line) {
  const words = line.trim().split(/\s+/).filter(Boolean);
  if (words[0] === 'yester') words.shift();
  const [command, ...rest] = words;
  switch (command) {
    case undefined: case 'today': return showToday();
    case 'add': case 'a': return save('note', rest);
    case 'todo': case 'todos': return rest.length ? save('todo', rest) : openTodos().map(todoLine).join('\n') || 'No open todos.';
    case 'done': return done(rest);
    case 'standup': return standup();
    case 'help': case '--help': case '-h': return HELP;
    case 'show': case 'edit': case 'list': case 'ls': case 'search': case 'export': case 'sync': case 'setup': case 'config': case 'completions':
      return `\`${command}\` works in the real yester, but not in this demo.`;
    default: return `error: unknown command '${command}'. Try \`help\`.`;
  }
}

function markdown() {
  const entries = notes.filter(note => note.date === today).map(note => {
    const marker = { note: '', done: `[done:${note.doneOn}] ` }[note.kind] ?? `[${note.kind}] `;
    return `## ${note.time} ${marker}${labels(note)}\n\n${note.text}\n`;
  });
  return [`# ${today} ${weekday}\n`, ...entries];
}

let shown = [];
function drawFile() {
  const parts = markdown();
  $('file').replaceChildren(...parts.flatMap((part, index) => {
    const changed = shown.length > 0 && shown[index] !== part;
    const element = document.createElement(changed ? 'mark' : 'span');
    element.textContent = part;
    return index ? ['\n', element] : [element];
  }));
  if (shown.length && parts.length > shown.length) $('file').scrollTop = $('file').scrollHeight;
  shown = parts;
}

function print(text, className) {
  const element = document.createElement('div');
  if (className) element.className = className;
  element.textContent = text;
  $('output').append(element);
}

function submit(line) {
  if (/^\s*(yester\s+)?clear\s*$/.test(line)) {
    $('output').replaceChildren();
    return;
  }
  print(/^\s*yester(\s|$)/.test(line) ? line.trim() : `yester ${line.trim()}`.trim(), 'typed');
  print(`${run(line)}\n\n`);
  drawFile();
  $('output').scrollTop = $('output').scrollHeight;
}

$('form').addEventListener('submit', event => {
  event.preventDefault();
  submit($('input').value);
  $('input').value = '';
});

for (const idea of ['yester standup', 'yester add moved sessions to Redis', 'yester todo write release notes', 'yester done billing', 'yester todo', 'yester help']) {
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = idea;
  button.addEventListener('click', () => submit(idea));
  $('ideas').append(button);
}

// The install command for the visitor's system.
const systems = [...document.querySelectorAll('[data-system]')];
function choose(system) {
  for (const button of systems) button.setAttribute('aria-pressed', button.dataset.system === system);
  for (const command of document.querySelectorAll('.command')) command.hidden = command.dataset.for !== system;
}
for (const button of systems) button.addEventListener('click', () => choose(button.dataset.system));
document.querySelector('.systems').hidden = false;
choose(/Windows/.test(navigator.userAgent) ? 'windows' : 'unix');

for (const button of document.querySelectorAll('.copy')) {
  button.hidden = !navigator.clipboard;
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(button.previousElementSibling.textContent);
      button.textContent = 'Copied';
    } catch {
      button.textContent = 'Failed';
    }
    setTimeout(() => { button.textContent = 'Copy'; }, 2000);
  });
}

$('filename').textContent = `${today.slice(0, 4)}/${today.slice(5, 7)}/${today}.md`;
drawFile();
submit('yester standup');
