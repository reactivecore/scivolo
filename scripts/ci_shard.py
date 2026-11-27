"""The share of one job of a GitLab `parallel:` job in a list of work items."""
import os


def mine(items):
    """Every CI_NODE_TOTAL-th item of `items` from the CI_NODE_INDEX-th (1-based) on; all of them
    outside a parallel job."""
    index, total = int(os.environ.get("CI_NODE_INDEX", "1")), int(os.environ.get("CI_NODE_TOTAL", "1"))
    return list(items)[index - 1::total]
