import type { ApprovalOption, ApprovalRequest, ChatResponse, Question, QuestionRequest } from "@kosmos/contracts";
import { Toggle, ToggleGroup } from "@ui-sdk/react/toggle";
import { ArrowLeft } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "../ui/button.tsx";

const OPTION_VARIANT: Readonly<Record<ApprovalOption["intent"], "default" | "secondary" | "ghost">> = { allow: "default", allowAlways: "secondary", deny: "ghost" };
/** Refusals first, the plain yes last, where the eye ends up. */
const OPTION_ORDER: readonly ApprovalOption["intent"][] = ["deny", "allowAlways", "allow"];

/** Something the agent wants to do and needs a yes for, asked where it happens: in the conversation. */
export function ApprovalCard({ request, onRespond }: { readonly request: ApprovalRequest; onRespond(response: ChatResponse): void }) {
  const options = request.options.toSorted((a, b) => OPTION_ORDER.indexOf(a.intent) - OPTION_ORDER.indexOf(b.intent));
  return (
    <div className="flex flex-col gap-3 rounded-xl depth-surface p-3.5">
      <p className="text-sm font-medium">{request.title}</p>
      {request.detail && <pre className="max-h-40 overflow-auto rounded-md border depth-well px-2.5 py-1.5 font-mono text-xs leading-5 whitespace-pre-wrap">{request.detail}</pre>}
      <div className="flex flex-wrap justify-end gap-2">
        {options.map((option) => (
          <Button key={option.id} size="sm" variant={OPTION_VARIANT[option.intent]} onClick={() => onRespond({ kind: "approval", optionId: option.id })}>
            {option.label}
          </Button>
        ))}
      </div>
    </div>
  );
}

type Answers = Readonly<Record<string, readonly string[]>>;

/** A single choice moves on by itself after this long, enough to see what was picked. */
const ADVANCE_MS = 200;

/** Answering an agent's questions one at a time; what's typed in the composer is the answer nobody offered. */
export interface QuestionFlow {
  readonly question: Question;
  readonly index: number;
  readonly count: number;
  readonly chosen: readonly string[];
  pick(label: string): void;
  back(): void;
  /** Answers the question with what was typed, or with what's chosen when nothing was. */
  submit(typed: string): void;
}

export function useQuestionFlow(request: QuestionRequest, onRespond: (response: ChatResponse) => void): QuestionFlow {
  const [index, setIndex] = useState(0);
  const [answers, setAnswers] = useState<Answers>({});
  const advancing = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => clearTimeout(advancing.current ?? undefined), []);
  const question = request.questions[index]!;
  const chosen = answers[question.id] ?? [];

  const settle = (answer: readonly string[]) => {
    if (answer.length === 0) return;
    const next = { ...answers, [question.id]: answer };
    setAnswers(next);
    if (index < request.questions.length - 1) return setIndex(index + 1);
    onRespond({ kind: "question", answers: Object.fromEntries(Object.entries(next).map(([id, values]) => [id, [...values]])) });
  };

  return {
    question,
    index,
    count: request.questions.length,
    chosen,
    pick(label) {
      const picked = toggled(chosen, label, question.multiSelect);
      setAnswers({ ...answers, [question.id]: picked });
      if (!question.multiSelect && picked.length > 0) advancing.current = setTimeout(() => settle(picked), ADVANCE_MS);
    },
    back: () => setIndex(Math.max(0, index - 1)),
    submit: (typed) => settle(typed === "" ? chosen : question.multiSelect ? [...chosen, typed] : [typed]),
  };
}

function toggled(current: readonly string[], label: string, multiSelect: boolean): string[] {
  if (current.includes(label)) return current.filter((existing) => existing !== label);
  return multiSelect ? [...current, label] : [label];
}

/** The question being answered, docked above the composer. */
export function QuestionPanel({ flow }: { readonly flow: QuestionFlow }) {
  const { question } = flow;
  useNumberKeys(question.options.length, (number) => flow.pick(question.options[number - 1]!.label));
  return (
    <div className="flex flex-col gap-3 rounded-xl depth-surface p-3.5">
      <div className="flex items-start gap-2">
        {flow.index > 0 && (
          <Button variant="ghost" size="icon-xs" aria-label="Previous question" title="Previous question" onClick={flow.back}>
            <ArrowLeft />
          </Button>
        )}
        <p className="min-w-0 flex-1 text-sm font-medium">{question.question}</p>
        {flow.count > 1 && (
          <span className="text-xs text-faint-foreground tabular-nums select-none">
            {flow.index + 1}/{flow.count}
          </span>
        )}
      </div>
      {question.options.length > 0 && (
        <ToggleGroup aria-label={question.question} orientation="vertical" multiple={question.multiSelect} value={[...flow.chosen]} className="flex flex-col gap-1">
          {question.options.map((option, optionIndex) => (
            <Choice key={option.label} number={optionIndex + 1} label={option.label} description={option.description} onToggle={() => flow.pick(option.label)} />
          ))}
        </ToggleGroup>
      )}
    </div>
  );
}

/** Digits pick an option, unless they're being typed somewhere. */
function useNumberKeys(count: number, onNumber: (number: number) => void) {
  const latest = useRef(onNumber);
  latest.current = onNumber;
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const number = Number(event.key);
      if (!Number.isInteger(number) || number < 1 || number > Math.min(count, 9)) return;
      if (event.ctrlKey || event.metaKey || event.altKey || isEditable(event.target)) return;
      event.preventDefault();
      latest.current(number);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [count]);
}

function isEditable(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || target.matches("input, textarea, select"));
}

interface ChoiceProps {
  readonly number: number;
  readonly label: string;
  readonly description: string | null;
  onToggle(): void;
}

/** Pressed while it's among the answers so far, which the group's value holds and `onToggle` keeps. */
function Choice({ number, label, description, onToggle }: ChoiceProps) {
  return (
    <Toggle
      value={label}
      onPressedChange={onToggle}
      className="flex w-full cursor-pointer items-baseline gap-2.5 rounded-md border border-transparent px-2.5 py-1.5 text-left text-sm text-muted-foreground outline-none select-none hover:bg-accent hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring data-pressed:border-primary data-pressed:bg-accent data-pressed:text-foreground"
    >
      {number <= 9 && <kbd className="font-mono text-xs text-faint-foreground">{number}</kbd>}
      <span className="shrink-0 text-foreground">{label}</span>
      {description && <span className="min-w-0 truncate text-xs">{description}</span>}
    </Toggle>
  );
}
