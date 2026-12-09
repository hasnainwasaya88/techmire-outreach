interface Props {
    label: string;
    name: string;
    type?: string;
    error?: string;
    defaultValue?: string | number | null;
    placeholder?: string;
    min?: number;
    max?: number;
    hint?: string;
    autoComplete?: string;
    readOnly?: boolean;
}

export default function Field({
    label,
    name,
    type = 'text',
    error,
    defaultValue,
    autoComplete,
    readOnly,
    placeholder,
    min,
    max,
    hint,
}: Props) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-slate-700">{label}</span>
            <input
                name={name}
                type={type}
                defaultValue={defaultValue ?? undefined}
                autoComplete={autoComplete}
                readOnly={readOnly}
                placeholder={placeholder}
                min={min}
                max={max}
                className="rounded-md border border-slate-300 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            />
            {hint && <span className="text-xs text-slate-500">{hint}</span>}
            {error && <span className="text-xs text-red-600">{error}</span>}
        </label>
    );
}
