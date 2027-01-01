# BudgetFlow

A local ledger for recording income and expenses, with a monthly dashboard.

## Features

- Add and edit dated entries with categories and notes.
- Review monthly income, expenses and balance.
- See expense totals by category.
- Export the ledger as JSON.
- Store entries in SQLite.

## Run

```sh
cargo run --release --locked
```

Open http://127.0.0.1:8084. Set `BUDGETFLOW_DB` to change the database path or `BUDGETFLOW_ADDR` to change the listening address.

Amounts are stored as integer hundredths. The dashboard uses a currency-neutral display, so keep one currency per database.

## License

MIT. See [LICENSE](LICENSE).

## AI assistance

AI tools assisted with code and documentation for this project. I apologize for not making that clear earlier.
