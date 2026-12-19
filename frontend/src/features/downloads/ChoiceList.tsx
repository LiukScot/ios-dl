import type { LucideIcon } from 'lucide-react';

import { t, type Key } from '../../lib/i18n';

export interface Option<Id> {
  id: Id;
  Icon: LucideIcon;
  title: string;
  detail: string;
}

/** A list with a switch on each row, and one on top for all of them. */
export function ChoiceList<Id extends string | number>({
  options,
  all,
  chosen,
  onChange
}: {
  options: Option<Id>[];
  all: Key;
  chosen: ReadonlySet<Id>;
  onChange: (chosen: Set<Id>) => void;
}) {
  const full = chosen.size === options.length;
  const toggle = (id: Id) => {
    const next = new Set(chosen);
    if (!next.delete(id)) next.add(id);
    onChange(next);
  };
  return (
    <ul className="list-group-segmented dl-file-choice">
      {options.length > 1 && (
        <li className="list-group-item">
          <label className="dl-row">
            <span className="dl-text dl-title">{t(all)}</span>
            <input
              type="checkbox"
              role="switch"
              className="form-check-input"
              checked={full}
              onChange={() => onChange(new Set(full ? [] : options.map((option) => option.id)))}
            />
          </label>
        </li>
      )}
      {options.map(({ id, Icon, title, detail }) => (
        <li key={id} className="list-group-item">
          <label className="dl-row dl-wrap">
            <span className="dl-thumb">
              <Icon aria-hidden />
            </span>
            <span className="dl-text">
              <span className="dl-title block">{title}</span>
              {detail && <span className="dl-detail block">{detail}</span>}
            </span>
            <input type="checkbox" role="switch" className="form-check-input" checked={chosen.has(id)} onChange={() => toggle(id)} />
          </label>
        </li>
      ))}
    </ul>
  );
}
