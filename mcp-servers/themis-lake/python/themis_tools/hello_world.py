"""Hello-world tool that exercises a real PyPI dependency (cowsay)."""

import cowsay


def greet(name: str) -> str:
    message = f"Hello, {name}, from Python!"
    return cowsay.get_output_string("cow", message)
