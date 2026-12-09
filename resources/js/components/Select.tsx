interface Props {
    label: string;
    name: string;
    options: { value: string; label: string }[];
    defaultValue?: string | number | null;
    error?: string;
    hint?: string;
    placeholder?: string;
}

export default function Select({ label, name, options, defaultValue, error, hint, placeholder }: Props) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-slate-700">{label}</span>
            <select
                name={name}
                defaultValue={defaultValue ?? ''}
                className="rounded-md border border-slate-300 bg-white px-3 py-2 focus:border-indigo-500 focus:outline-none"
            >
                {placeholder !== undefined && <option value="">{placeholder}</option>}
                {options.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </select>
            {hint && <span className="text-xs text-slate-500">{hint}</span>}
            {error && <span className="text-xs text-red-600">{error}</span>}
        </label>
    );
}
