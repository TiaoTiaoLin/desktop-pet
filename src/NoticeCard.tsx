import { Icon } from "./Icons";

export type Notice = {
  id: string;
  icon: string;
  text: string;
  buttons: { action: string; label: string }[];
  /** "quiz": the "quiz:<n>" buttons are answers, shown as a grid. */
  style?: "quiz";
};

/** Something Mochi tells you on its own, such as a due reminder. */
export default function NoticeCard({ notice, onAction }: { notice: Notice; onAction: (action: string) => void }) {
  const quiz = notice.style === "quiz";
  const answers = quiz ? notice.buttons.filter((b) => b.action.startsWith("quiz:")) : [];
  const buttons = quiz ? notice.buttons.filter((b) => !b.action.startsWith("quiz:")) : notice.buttons;
  return (
    <div className={quiz ? "notice quiz" : "notice"} role="alert">
      <div className="notice-text">
        <span className="notice-icon">{notice.icon}</span>
        {notice.text}
      </div>
      {answers.length > 0 && (
        <div className="notice-answers">
          {answers.map((b) => (
            <button key={b.action} onClick={() => onAction(b.action)}>
              {b.label}
            </button>
          ))}
        </div>
      )}
      <div className="notice-buttons">
        {buttons.map((b, i) => (
          <button key={b.action} className={i === 0 && answers.length === 0 ? "primary" : ""} onClick={() => onAction(b.action)}>
            {b.label}
          </button>
        ))}
        <button className="notice-reply" onClick={() => onAction("reply")} title="Talk to Mochi" aria-label="Talk to Mochi">
          <Icon name="chat" />
        </button>
      </div>
    </div>
  );
}
