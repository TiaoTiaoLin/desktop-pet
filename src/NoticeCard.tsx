import { Icon } from "./Icons";

export type Notice = {
  id: string;
  icon: string;
  text: string;
  buttons: { action: string; label: string }[];
};

/** Something Mochi tells you on its own, such as a due reminder. */
export default function NoticeCard({ notice, onAction }: { notice: Notice; onAction: (action: string) => void }) {
  return (
    <div className="notice" role="alert">
      <div className="notice-text">
        <span className="notice-icon">{notice.icon}</span>
        {notice.text}
      </div>
      <div className="notice-buttons">
        {notice.buttons.map((b, i) => (
          <button key={b.action} className={i === 0 ? "primary" : ""} onClick={() => onAction(b.action)}>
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
