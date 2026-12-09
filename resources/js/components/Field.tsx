interface Props {
    label: string;
    name: string;
    type?: string;
    error?: string;
    defaultValue?: string | null;
    autoComplete?: string;
    readOnly?: boolean;
}

export default function Field({ label, name, type = 'text', error, defaultValue, autoComplete, readOnly }: Props) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-slate-700">{label}</span>
            <input
                name={name}
                type={type}
                defaultValue={defaultValue ?? undefined}
                autoComplete={autoComplete}
                readOnly={readOnly}
                className="rounded-md border border-slate-300 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            />
            {error && <span className="text-xs text-red-600">{error}</span>}
        </label>
    );
}
