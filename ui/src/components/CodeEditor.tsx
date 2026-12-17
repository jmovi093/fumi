import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap, type CompletionContext } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { javascript } from '@codemirror/lang-javascript';
import { json } from '@codemirror/lang-json';
import { markdown } from '@codemirror/lang-markdown';
import { xml } from '@codemirror/lang-xml';
import { bracketMatching, foldGutter, foldKeymap, HighlightStyle, indentOnInput, syntaxHighlighting } from '@codemirror/language';
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
import { Compartment, EditorState, type Extension } from '@codemirror/state';
import {
  Decoration,
  drawSelection,
  EditorView,
  hoverTooltip,
  keymap,
  lineNumbers,
  MatchDecorator,
  placeholder as placeholderText,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from '@codemirror/view';
import { tags } from '@lezer/highlight';
import clsx from 'clsx';
import { useEffect, useRef } from 'react';
import type { VarMap } from '../types';

export type Language = 'json' | 'javascript' | 'xml' | 'markdown' | 'text';

const DYNAMIC = ['$guid', '$timestamp', '$isoTimestamp', '$randomInt', '$randomUUID', '$randomBoolean', '$randomFirstName', '$randomLastName', '$randomFullName', '$randomEmail'];

const highlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: [tags.propertyName, tags.attributeName], color: 'var(--syn-key)' },
    { tag: [tags.string, tags.special(tags.string)], color: 'var(--syn-string)' },
    { tag: [tags.number, tags.bool, tags.null, tags.atom], color: 'var(--syn-number)' },
    { tag: [tags.keyword, tags.operatorKeyword, tags.tagName], color: 'var(--syn-keyword)' },
    { tag: tags.comment, color: 'var(--text-3)', fontStyle: 'italic' },
    { tag: [tags.function(tags.variableName), tags.function(tags.propertyName)], color: 'var(--syn-function)' },
    { tag: tags.heading, fontWeight: '600' },
  ]),
);

const languages: Record<Language, () => Extension> = {
  json: () => json(),
  javascript: () => javascript(),
  xml: () => xml(),
  markdown: () => markdown(),
  text: () => [],
};

function lookup(vars: VarMap, name: string) {
  if (name.startsWith('$')) return DYNAMIC.includes(name) ? { value: 'se genera al enviar', source: 'dinámica' } : undefined;
  const direct = vars[name];
  if (direct) return direct;
  const [head, ...path] = name.split('.');
  const root = vars[head!];
  if (!root || !path.length) return undefined;
  let value: unknown = root.value;
  for (const part of path) value = (value as Record<string, unknown> | undefined)?.[part];
  return value === undefined ? undefined : { value, source: root.source };
}

/** Colorea `{{variables}}`, muestra su valor al pasar el cursor y las autocompleta. */
function variables(vars: VarMap): Extension {
  const decorator = new MatchDecorator({
    regexp: /\{\{([^{}]*)\}\}/g,
    decoration: (match) => Decoration.mark({ class: lookup(vars, match[1]!) ? 'cm-var' : 'cm-var cm-var-missing' }),
  });
  const marks = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = decorator.createDeco(view);
      }
      update(update: ViewUpdate) {
        this.decorations = decorator.updateDeco(update, this.decorations);
      }
    },
    { decorations: (plugin) => plugin.decorations },
  );

  const hover = hoverTooltip((view, pos) => {
    const line = view.state.doc.lineAt(pos);
    for (const match of line.text.matchAll(/\{\{([^{}]*)\}\}/g)) {
      const from = line.from + match.index;
      const to = from + match[0].length;
      if (pos < from || pos > to) continue;
      const name = match[1]!;
      const found = lookup(vars, name);
      return {
        pos: from,
        end: to,
        above: true,
        create() {
          const dom = document.createElement('div');
          dom.className = 'var-tip';
          const source = dom.appendChild(document.createElement('span'));
          source.textContent = found ? found.source : 'sin definir';
          const value = dom.appendChild(document.createElement('code'));
          if (found) value.textContent = typeof found.value === 'string' ? found.value : JSON.stringify(found.value);
          else value.textContent = 'Defínela en el entorno activo';
          return { dom };
        },
      };
    }
    return null;
  });

  const complete = (context: CompletionContext) => {
    const open = context.matchBefore(/\{\{[$\w.-]*/);
    if (!open) return null;
    const closed = context.state.sliceDoc(context.pos, context.pos + 2) === '}}';
    return {
      from: open.from + 2,
      options: [...Object.keys(vars), ...DYNAMIC].map((name) => ({
        label: name,
        detail: vars[name]?.source ?? 'dinámica',
        apply: closed ? name : `${name}}}`,
      })),
      validFor: /^[$\w.-]*$/,
    };
  };

  return [marks, hover, autocompletion({ override: [complete], icons: false })];
}

interface Props {
  value: string;
  onChange?: (value: string) => void;
  language?: Language;
  singleLine?: boolean;
  placeholder?: string;
  vars?: VarMap;
  readOnly?: boolean;
  wrap?: boolean;
  label: string;
  onEnter?: () => void;
  /** Si devuelve true, el texto pegado ya se proceso. */
  onPaste?: (text: string) => boolean;
  className?: string;
}

export function CodeEditor(props: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  const latest = useRef(props);
  latest.current = props;
  const varsSlot = useRef(new Compartment());
  const languageSlot = useRef(new Compartment());
  const { value, vars, language = 'text', singleLine, readOnly, wrap } = props;

  useEffect(() => {
    const extensions: Extension[] = [
      history(),
      drawSelection(),
      highlight,
      languageSlot.current.of(languages[language]()),
      varsSlot.current.of(vars ? variables(vars) : []),
      EditorView.contentAttributes.of({ 'aria-label': latest.current.label, autocapitalize: 'off', spellcheck: 'false' }),
      EditorView.updateListener.of((update) => {
        const text = update.state.doc.toString();
        if (update.docChanged && text !== latest.current.value) latest.current.onChange?.(text);
      }),
      EditorView.domEventHandlers({
        paste(event) {
          const text = event.clipboardData?.getData('text/plain') ?? '';
          if (!latest.current.onPaste?.(text)) return false;
          event.preventDefault();
          return true;
        },
      }),
      keymap.of([
        ...closeBracketsKeymap,
        ...completionKeymap,
        ...(singleLine
          ? [{ key: 'Enter', run: () => (latest.current.onEnter?.(), true) }]
          : [indentWithTab, ...searchKeymap, ...foldKeymap]),
        ...defaultKeymap,
        ...historyKeymap,
      ]),
    ];
    if (props.placeholder) extensions.push(placeholderText(props.placeholder));
    if (readOnly) extensions.push(EditorState.readOnly.of(true));
    if (wrap) extensions.push(EditorView.lineWrapping);
    if (singleLine) {
      extensions.push(EditorState.transactionFilter.of((tr) =>
        tr.newDoc.lines > 1
          ? [{ changes: { from: 0, to: tr.startState.doc.length, insert: tr.newDoc.toString().replace(/\r?\n/g, ' ') } }]
          : tr,
      ));
    } else {
      extensions.push(lineNumbers(), foldGutter(), bracketMatching(), highlightSelectionMatches(), search({ top: true }));
      if (!readOnly) extensions.push(indentOnInput(), closeBrackets());
    }
    view.current = new EditorView({
      parent: host.current!,
      state: EditorState.create({ doc: latest.current.value, extensions }),
    });
    return () => view.current?.destroy();
    // El editor se crea una vez; lo que cambia se reconfigura abajo.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [singleLine, readOnly, wrap]);

  useEffect(() => {
    const editor = view.current;
    if (editor && editor.state.doc.toString() !== value) {
      editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: value } });
    }
  }, [value]);

  useEffect(() => {
    view.current?.dispatch({ effects: varsSlot.current.reconfigure(vars ? variables(vars) : []) });
  }, [vars]);

  useEffect(() => {
    view.current?.dispatch({ effects: languageSlot.current.reconfigure(languages[language]()) });
  }, [language]);

  return <div ref={host} className={clsx('editor', singleLine && 'editor-line', readOnly && 'editor-readonly', props.className)} />;
}
